# ADR 0021 — Cây trợ năng: trình đọc màn hình đọc và điều khiển được ứng dụng Macon

> **Nói ngắn gọn**
> 1. Người khiếm thị dùng máy tính nhờ trình đọc màn hình (Narrator, NVDA). Hôm nay chúng không thấy gì trong ứng dụng Macon.
> 2. Cách làm: macon-ui đưa cho engine một danh sách "đây là nút Lưu, đây là ô Họ tên"; engine chuyển nó cho Windows.
> 3. Không ai bật trình đọc thì không dựng danh sách này. Làm cho Windows trước.
> 4. Bước đầu (A0) là một bản thử bỏ đi. Phần máy tự kiểm (A0.1–A0.3) được làm trước, xếp sau việc Beta.
> 5. Phần còn lại (A0.4) cần **một người** ngồi nghe Narrator và NVDA; máy không nghe thay được. Chủ dự án còn phải chỉ định người đó.

- **Trạng thái: Chấp nhận — 2026-12-24** (Opus quyết theo ủy quyền chủ dự án 2026-12-24). Phạm vi duyệt: hướng thiết kế và Q1–Q6 (mục 7). **API ở mục 3 chỉ chốt sau khi A0 đạt**; trước đó không thêm API công khai nào. Chưa có mã, chưa thêm phụ thuộc nào.
- **Bổ sung (mục 9): Chấp nhận 2026-12-25: chủ dự án giao Opus soát, chấp nhận.** Nội dung: bẫy mới đọc được từ mã AccessKit (F10–F18, **A0 phải thử**), tám loại widget macon-ui có thêm, luồng, nền sau Windows. Cùng lần này, Q5 và hàng A0 (mục 5) đổi thứ tự: phần tự động của A0 không còn chờ người kiểm. Phần còn lại của mục 1–8 giữ nguyên.
- **Kế hoạch theo bước nhỏ và bảng kiểm tay:** `changes/WP-A11Y.md`.
- **Còn chờ chủ dự án:** chỉ định người kiểm tay Narrator và NVDA, **trước A0.4** (Q5). A0.1–A0.3 không chờ việc này.
- **Còn chờ PM:** chọn nơi build bản Windows, trước A0.1.
- **Ngày:** 2026-12-23
- **Issue:** #293 (đích: Production, không chặn Beta). Điều kiện xong của issue: (1) thiết kế được duyệt để công bố vai trò, tên, focus và hành động trên Windows; (2) widget chuẩn và ô nhập chữ của macon-ui đọc và thao tác được bằng Narrator và NVDA, kiểm tay.
- **Phạm vi:**
  - Hợp đồng cây trợ năng giữa macon-ui và engine, và cách engine nối cây đó với UI Automation (UIA) của Windows.
  - Danh sách gói việc ở cả hai repo.
  - **Ngoài phạm vi:** Linux (AT-SPI), macOS, Android, cầu nối DOM cho web (ADR 0018 QĐ-8 đã để thành ADR riêng); độ tương phản, cỡ chữ, chế độ tương phản cao, giảm chuyển động; nội dung bên trong terminal (`Canvas`).
- **Liên quan:** ADR 0016 (chữ, clipboard), ADR 0017 (định danh node, `UiHost`), ADR 0018 (web), ADR 0009 (UI phụ thuộc engine, một chiều; văn bản không có trong repo này).
- **Mốc mã đã đọc:** engine `cc482810`; macon-ui `93e1995`, riêng danh sách widget (QĐ-8) đối chiếu lại với `410129e`. AccessKit đọc từ mã nguồn trên crates.io: `accesskit` 0.25.2, `accesskit_consumer` 0.39.3, `accesskit_windows` 0.35.3, `accesskit_winit` 0.34.3.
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
| F2 | Bộ nối có một `RefCell`, và nhiều chỗ `borrow_mut` nó: `WM_GETOBJECT` (giữ cả lúc gọi hàm xin cây đầu tiên); `WM_SETFOCUS`, `WM_KILLFOCUS`; vào và ra vòng kéo cửa sổ (`WM_ENTERSIZEMOVE`, `WM_EXITSIZEMOVE`) và vòng menu (`WM_ENTERMENULOOP`, `WM_EXITMENULOOP`); `update_if_active` (giữ trong lúc chạy hàm dựng cây). Mượn lồng là **panic** trong hàm xử lý thông điệp | Dựng cây xong **trước** khi gọi `update_if_active`. Hàm truyền vào và hàm xin cây đầu tiên không được gọi API cửa sổ nào, kể cả thứ chỉ đổi focus, kéo cửa sổ hay mở menu. A0 thử từng thông điệp này |
| F3 | Phát sự kiện (`QueuedEvents::raise`) có thể làm cửa sổ nhận `WM_GETOBJECT` lồng | Không giữ khoá hay mượn nào khi phát |
| F4 | Hàm nhận hành động có thể chạy ở luồng khác | Chỉ xếp hàng rồi đánh thức; không chạm trạng thái UI ở đó |
| F5 | Trên Windows không có tín hiệu "trình đọc đã tắt" (`accesskit_winit` bỏ qua hàm xử lý đó) | Đã bật thì bật tới khi cửa sổ đóng. Chi phí khi bật phải nhỏ |
| F6 | Chưa có `ScrollPattern`, `GridPattern`, `TablePattern`; có `ScrollItem`, `Invoke`, `Toggle`, `Value`, `Text`, `SelectionItem`, `ExpandCollapse`, `PositionInSet`, `SizeOfSet` | Danh sách đọc được "3 trên 200"; bảng chỉ đọc được theo hàng, không điều hướng theo ô |
| F7 | `character_lengths` là `u8` cho mỗi ký tự; ô nhập chữ chỉ có `TextPattern` khi có node `TextRun` | Grapheme dài hơn 255 byte phải được chia; ô nhập phải kèm `TextRun` |
| F8 | Bộ nối Windows không đòi mã `unsafe` ở phía gọi (`SubclassingAdapter::new`, `HWND(..)` đều là lời gọi an toàn) | Giữ được `unsafe_code = "forbid"` |
| F9 | Bộ nối Windows chỉ phát `Click`, `Focus`, `Expand`, `Collapse`, `ScrollIntoView`, `SetValue`, `SetTextSelection`. Nó **không bao giờ** phát `Increment`, `Decrement`, `ReplaceSelectedText`. `SetValue` chở chuỗi (`ValuePattern`) hoặc số `f64` (`RangeValuePattern`, có khi node có giá trị số) | Thanh chia được chỉnh bằng một số, không bằng tăng/giảm. API phải chở được số (QĐ-9) |

---

## 2. Quyết định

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
- **Điều `cargo deny` có thể không thấy:** **cả ba** crate `accesskit`, `accesskit_consumer` và `accesskit_windows` có phần lấy từ Chromium, ghi trong đầu tệp là theo giấy phép kiểu BSD ở tệp `LICENSE.chromium`:

  | Tệp | Dòng bản quyền |
  |---|---|
  | `accesskit/src/lib.rs` | `Copyright 2018 The Chromium Authors. All rights reserved.` |
  | `accesskit_consumer/src/iterators.rs` | `Copyright 2018 The Chromium Authors. All rights reserved.` |
  | `accesskit_consumer/src/node.rs` | `Copyright 2021 The Chromium Authors. All rights reserved.` |
  | `accesskit_windows/src/node.rs` | `Copyright 2021 The Chromium Authors. All rights reserved.` |

  Manifest không khai điều này, và gói `.crate` đã tải không kèm tệp giấy phép nào.
- Giấy phép BSD 3 điều khoản đòi giữ dòng bản quyền khi phát hành bản nhị phân. Vì vậy WP thêm phụ thuộc phải lấy nguyên văn `LICENSE.chromium` từ kho AccessKit, thêm mục ghi công nêu cả ba crate với cả hai dòng bản quyền 2018 và 2021, và nói cho người dùng SDK biết ứng dụng của họ cũng phải kèm. Đây là cách đọc của người viết, không phải ý kiến pháp lý.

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
| `List`, `VirtualList` | Danh sách | tên ứng dụng đặt | Tổng số mục; focus |
| `ListEntry::Item` | Mục | chữ chính, phụ, huy hiệu, chữ cuối | Đang chọn, thứ mấy trên tổng; nhấn, cuộn tới |
| `ListEntry::Header` | Mục (tiêu đề nhóm) | tiêu đề | Mở/thu khi có `on_toggle` |
| `ListEntry::Cells` (`TableRow`) | Hàng | chữ các ô, kèm tên cột | Như `ListEntry::Item`. Con là các `Cell` |
| Ô của `TableRow` | `Cell`, node con của hàng | chữ của ô | Widget đặt bằng `TableRow::widget` là **node con của ô**, giữ vai trò, focus và hành động riêng |
| `Table` | Bảng, đọc theo hàng (F6) | tên ứng dụng đặt | Con: các tiêu đề cột, vạch chỉnh cột, các hàng |
| Tiêu đề cột của `Table` | `ColumnHeader` | tên cột | Cột sắp xếp được (`TableColumn::sort` cùng `Table::on_sort`): **nhấn**, và chiều đang sắp nằm trong mô tả |
| `Modal` | Hộp thoại, modal | tên ứng dụng đặt | Phần bên dưới không có trong cây khi modal mở |
| `TextInput`, `TextArea` | Ô nhập một dòng, nhiều dòng | tên ứng dụng đặt; `placeholder` là gợi ý, không thay tên | Giá trị, con trỏ, vùng chọn (QĐ-10) |
| `ScrollView`, `ScrollRow` | Vùng cuộn (dọc, ngang) | — | Con ngoài vùng nhìn vẫn có trong cây; cuộn tới |
| `SplitPane` | Nhóm (`Group`) | tên ứng dụng đặt | Con: các ô và các `Splitter` xen giữa |
| `Splitter` | Thanh chia | tên ứng dụng đặt | Giá trị số kèm nhỏ nhất, lớn nhất, bước; `SetNumericValue` (F9) |
| `Dock` | Nhóm (`Group`) | tên ứng dụng đặt | Con: các thanh tab (như `TabBar`), nội dung, và `Splitter` |
| `Image` | Ảnh | chữ thay thế; không có thì bỏ khỏi cây | — |
| `Canvas` | Canvas | tên ứng dụng đặt | Chỉ tên và focus |
| `Panel`, `Row`, `Column`, `Stack` | Không có node, con nối thẳng lên cha | — | — |

- **Hàng của bảng:** tên hàng gộp chữ các ô để đọc một lượt, nhưng gộp vào tên là chưa đủ. Ô có thể chứa nút hay ô đánh dấu, nên ô và widget trong ô phải là node thật.
- **`Table`, `SplitPane`, `Dock` trước A5:** ánh xạ đầy đủ là việc của A5. Từ A3 chúng đã phải có node `Group`, để nội dung con không biến mất khỏi cây (Q4).
- **Focus:** danh sách đang focus thì báo focus ở **hàng hoạt động** (`active_item`), không phải ở danh sách. Trình đọc nhờ đó đọc từng hàng khi bấm mũi tên. Focus nằm ở widget không có node thì báo ở gốc.
- **Danh sách ảo:** chỉ các hàng đã dựng có node, kèm tổng số và thứ tự. Không dựng hàng ngoài khung chỉ để đọc.
- **Nút thanh tiêu đề tự vẽ** là `Button` thường. Ứng dụng phải đặt tên ("Đóng", "Thu nhỏ") vì nhãn chỉ là biểu tượng.
- Bảng này là một `match` đầy đủ trên `ElementKind`, như `classify` của ADR 0017 QĐ-2. Thêm widget mà quên trợ năng thì không biên dịch được.

### QĐ-9 — Hành động đi cùng đường với input

- Trình đọc yêu cầu, engine xếp hàng, vòng lặp phát `PlatformEvent::AccessibilityAction`. macon-ui đưa nó vào **cùng hàm xử lý** với chuột và bàn phím. Không có đường thứ hai làm đổi trạng thái ứng dụng.
- **Kiểm lại lúc nhận**, vì UI có thể đã đổi: node còn tồn tại, không vô hiệu, nằm trong modal trên cùng, hành động có trong danh sách node đã công bố. Không đạt thì bỏ và đếm.
- Hàng đợi tối đa 64 yêu cầu. Đầy thì bỏ yêu cầu mới và đếm.
- Hành động V1: nhấn, focus, cuộn tới, mở/thu, đặt giá trị chữ (`SetValue`), đặt giá trị số (`SetNumericValue`).
- **Không có** tăng, giảm, thay vùng chọn: `accesskit_windows` 0.35.3 không bao giờ phát chúng (F9), nên biến thể đó là mã chết. Đặt vùng chọn (`SetSelection`) do A4 thêm; `AccessAction` là `#[non_exhaustive]` nên thêm sau không phá.
- `SetNumericValue` mang `f64` từ chương trình ngoài và bộ nối không kiểm khoảng. Engine bỏ số không hữu hạn và đếm; macon-ui kẹp vào khoảng của `Splitter` rồi đi cùng đường với kéo vạch.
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
| Hành động | Headless bật trợ năng, `InputScript` đưa `AccessibilityAction` vào, đọc cây cuối (xem dưới) | CI |
| UIA thật | Kịch bản PowerShell dùng `System.Windows.Automation` đọc cây của một ví dụ và bấm một nút. Không cần `unsafe` trong repo | Máy Windows có màn hình. Chạy được trên CI hay không: chưa kiểm |
| Narrator và NVDA | Kiểm tay theo bảng trong WP A6 | Máy thật, do người làm |

**Headless:**

- `HeadlessConfig::with_accessibility(true)` bật trợ năng; mặc định tắt. Khi bật, `Context::accessibility_active()` là `true` và driver phát `AccessibilityRequested` một lần, sau `Resized` đầu tiên, như khi có trình đọc hỏi.
- Lấy cây: `HeadlessRunner::run_with_accessibility` nhận thêm hàm `on_tree`, gọi với mỗi cây hợp lệ được áp. Lần gọi cuối là **cây cuối**. Lý do dùng hàm gọi lại: `run` tiêu thụ cả runner lẫn ứng dụng, giống cách `on_frame` trả ảnh. Không cần GPU.
- `InputScript` **nhận** `AccessibilityAction` và **từ chối** `AccessibilityRequested` bằng `Error::InvalidEvent`: sự kiện đó do engine sở hữu, như `Woken` hay `Timer` (`engine_owned_name`). Kịch bản có `AccessibilityAction` mà chưa bật trợ năng thì `run` trả lỗi, vì cửa sổ thật không bao giờ phát hành động khi chưa bật.

Test tự động đạt **không** thay được kiểm tay. Issue chỉ đóng khi bảng kiểm tay có kết quả thật.

---

## 3. API công khai đề xuất — **chốt sau A0**

Mọi mục đều mới và là cộng thêm. Hướng và hình dạng đã duyệt (Opus quyết theo ủy quyền chủ dự án 2026-12-24). Chữ ký chốt sau khi A0 đạt, trước A1.

```rust
// macon_engine::accessibility (module mới, dữ liệu thuần)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AccessNodeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AccessRole {
    Window, Label, Button, CheckBox, TabList, Tab, List, ListItem, Table, Row, Cell, ColumnHeader, Dialog,
    TextInput, MultilineTextInput, TextRun, ScrollView, Splitter, Image, Canvas, Group,
}

/// Dựng bằng `new(role)` và `with_*`: tên, mô tả, giá trị chữ, giá trị số
/// (kèm nhỏ nhất, lớn nhất, bước), khung (dp), con, trạng thái, hành động, chữ.
/// `Debug` không in nội dung.
pub struct AccessNode { /* riêng tư */ }

/// `new(root, focus)`, rồi `push(id, node)`. Đọc lại được (gốc, focus, node theo id) để test soi cây.
pub struct AccessTree { /* riêng tư */ }

/// `Clone` và `PartialEq` vì `PlatformEvent` derive chúng. Không `Eq` vì có `f64`.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub enum AccessAction {
    Press, Focus, ScrollIntoView, Expand, Collapse,
    SetValue(String),
    SetNumericValue(f64),
    // A4 thêm `SetSelection`.
}
/// Viết tay: chỉ in tên biến thể, không in chữ hay số (QĐ-11).
impl fmt::Debug for AccessAction { /* .. */ }

// Context
pub fn accessibility_active(&self) -> bool;
/// Lệnh hoãn, lần gọi cuối thắng. Chưa bật thì bỏ qua và trả `Ok`.
pub fn set_accessibility_tree(&mut self, tree: AccessTree) -> Result<(), Error>;

// PlatformEvent (đã `#[non_exhaustive]`)
AccessibilityRequested,                 // engine sở hữu, `InputScript` từ chối
AccessibilityAction { target: AccessNodeId, action: AccessAction },

// HeadlessConfig (đã `#[non_exhaustive]`, vẫn `Copy`), mặc định `false`
pub const fn with_accessibility(self, enabled: bool) -> Self;

// HeadlessRunner: như `run`, thêm `on_tree`; lần gọi cuối là cây cuối
pub fn run_with_accessibility(
    self, app: impl App, on_frame: impl FnMut(&Image), on_tree: impl FnMut(&AccessTree),
) -> Result<(), Error>;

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
| Tăng cỡ bản nhị phân phát hành trên Windows | 1 MiB; A0 đo, vượt thì **hỏi lại chủ dự án** trước khi vào `main` | A0 |

Cây đang giữ là bộ nhớ CPU của engine. A2 đăng ký nó vào `MemoryLedger` loại `Other` (chỉ ghi nhận, ADR 0017 QĐ-12): không được đuổi cây khi trình đọc đang dùng.

## 5. Gói việc

Cỡ là so sánh giữa các gói với nhau, không phải ước lượng thời gian.

| WP | Repo | Nội dung | Phụ thuộc | Cỡ |
|---|---|---|---|---|
| **A0** Thử | nhánh bỏ đi | Cửa sổ engine thật với ba node (nhãn, nút, ô nhập) nối `accesskit_windows`. Trả lời: Narrator và NVDA có thấy không; gắn vào cửa sổ của `winit` có ổn không, và có mượn lồng không (ca thử F2 dưới bảng); phát sự kiện có gọi lồng vào vòng lặp không; cỡ bản nhị phân; thời gian mở; các bẫy F10–F18 có đúng như đọc mã không | **A0.1–A0.3 (tự động):** làm trước, sau việc Beta; cần PM chọn nơi build Windows. **A0.4 (người nghe):** cần chủ dự án chỉ định người kiểm (Q5) | S |
| **A1** Dữ liệu | engine | Module `accessibility`, kiểm hợp lệ, so khác, luật ranh giới, headless (`with_accessibility`, `run_with_accessibility`) và `InputScript` | A0 đạt, chốt API | M |
| **A2** Windows | engine | Phụ thuộc mới, bộ nối trong `platform/`, hàng đợi hành động, `cargo deny` qua, ghi công giấy phép (ba crate, QĐ-3), kịch bản UIA | A0 đạt, A1 | M |
| **A3** Widget | macon-ui | Dựng cây, định danh, tên, focus, hành động cho mọi widget trừ ô nhập chữ, bảng, dock và thanh chia. `Table`, `Dock`, `SplitPane` có node `Group` và con của chúng vẫn vào cây | A1 (kiểm thật cần A2) | L |
| **A4** Ô nhập chữ | macon-ui | `TextInput`, `TextArea`: chữ, con trỏ, vùng chọn, đặt giá trị; thêm `AccessAction::SetSelection` | A3 | L |
| **A5** Phần còn lại | macon-ui | `Table` (hàng, ô, widget trong ô, tiêu đề cột nhấn được), `Dock`, `SplitPane`/`Splitter` (`SetNumericValue`), tên cho `Canvas` | A3 | M |
| **A6** Kiểm tay và tài liệu | cả hai | Bảng Narrator và NVDA; sửa `docs/SDK.md`, `docs/RELEASE_NOTES.md` | A2–A5 | M |

- **A0 là cổng.** Rủi ro lớn nhất là Narrator và NVDA với cửa sổ `winit`: chưa ai thử. Không đạt thì dừng, sửa ADR này. A0 chỉ đạt khi có cả A0.4: A0.1–A0.3 xong vẫn **chưa** được chốt hay thêm API công khai.
- **Máy chạy A0:** không chạy trên máy RTX khi máy đó đang kiểm tay hoặc đang chạy soak 8 giờ.
- **Ca thử F2 trong A0**, với trình đọc đang bật và cây được cập nhật liên tục: chuyển focus cửa sổ qua lại (Alt+Tab); kéo và đổi cỡ cửa sổ; mở và đóng menu hệ thống; trình đọc hỏi cây đúng lúc cập nhật. Đạt khi không panic, không treo, và focus vẫn đúng sau mỗi ca.
- Bảng kiểm tay của A6, chạy với cả Narrator và NVDA: Tab qua mọi widget; mũi tên trong danh sách và tab; nhấn nút; đổi ô đánh dấu; mở và đóng hộp thoại; gõ, xoá, chọn, đọc từng ký tự và từng từ; gõ tiếng Việt; nút thanh tiêu đề tự vẽ; DPI khác 100 %; bật trình đọc sau khi ứng dụng đã mở; mất GPU rồi phục hồi.
- Mức tối thiểu để đóng #293: A0–A4 và A6. A5 không chặn Production (Q4); chưa xong thì ghi vào giới hạn đã biết.
- Giữ dòng "Không có cây trợ năng" trong `docs/RELEASE_NOTES.md` cho tới khi A6 có kết quả kiểm tay thật.

## 6. Hệ quả

- Cộng thêm, không phá biên dịch ngoài crate: một module, hai phương thức `Context`, hai biến thể `PlatformEvent`, một biến thể `Error`, một phương thức `HeadlessConfig`, một phương thức `HeadlessRunner`. Trong crate, mọi `match` đầy đủ trên `PlatformEvent` phải thêm nhánh (vd. `engine_owned_name` ở `headless.rs`).
- Mọi ứng dụng Windows dùng engine có thêm 4 crate và một lớp chặn thông điệp của cửa sổ (window subclassing), kể cả khi không ai dùng trình đọc.
- Người viết ứng dụng có thêm việc: đặt tên cho nút biểu tượng, ô nhập, hộp thoại và ảnh.
- Widget mới từ nay phải khai vai trò và tên.
- macon-ui phải nâng `rev` của engine trước A3.

## 7. Quyết định đã chốt và việc còn mở

**Opus quyết theo ủy quyền chủ dự án 2026-12-24:**

| # | Câu hỏi | Quyết |
|---|---|---|
| Q1 | Thêm `accesskit` và `accesskit_windows` (kéo theo `accesskit_consumer`, `uuid`)? | **Có**, chỉ dưới `cfg(windows)`. Vào `main` ở A2, sau khi A0 đạt và `cargo deny` qua. Web và di động không kéo gì |
| Q2 | Production chỉ cần Windows? | **Có**, chỉ Windows. Linux và macOS làm sau |
| Q3 | Cho ứng dụng công tắc tắt trợ năng? | **Không có công tắc** |
| Q4 | `Table`, `Dock`, `SplitPane` có chặn Production không? | **Không chặn** (đều Experimental). Nhưng A3 phải cho chúng node `Group` để nội dung con không mất |
| Q5 | Ai kiểm tay Narrator và NVDA, trên máy nào? | Kiểm trên máy Windows 11 hiện có. **Chủ dự án cần chỉ định người kiểm trước A0.4** (chưa có). Sửa 2026-12-25: A0.1–A0.3 là phần tự động, làm trước được, sau việc Beta; A0.4 và API công khai vẫn chờ người nghe. Mời người dùng trình đọc thật là nên có, không chặn |
| Q6 | Ghi công phần Chromium (QĐ-3) và yêu cầu người dùng SDK kèm theo? | **Có** |
| — | Engine tự so khác (QĐ-6) | **Duyệt** |
| — | Tên vai trò | **Duyệt**, thêm `Cell` và `ColumnHeader` |
| — | Cỡ bản nhị phân | A0 đo; tăng quá 1 MiB thì hỏi lại chủ dự án |
| — | Phạm vi | Đúng Production, không chặn Beta |

**Còn mở:** người kiểm tay (Q5, chủ dự án); nơi build Windows cho A0 (PM); chữ ký API ở mục 3 (chốt sau A0); mọi điều ở mục 8.

**Để sau:** Linux qua `accesskit_unix` (kéo D-Bus và bộ chạy bất đồng bộ, cần xét riêng); macOS; cầu nối DOM; nội dung terminal; vùng đọc tự động (live region) cho thông báo; điều hướng bảng theo ô.

## 8. Chưa kiểm chứng

- Chưa chạy AccessKit với engine. Chưa thử Narrator hay NVDA.
- NVDA có dùng UIA cho cửa sổ do `winit` tạo hay không: chưa biết, A0 trả lời.
- Gắn lớp chặn thông điệp cùng với `winit` và khung tự vẽ: đọc mã thấy cách này được `accesskit_winit` dùng, nhưng chưa thử với vòng lặp của engine.
- Thứ tự huỷ: bộ nối nên bị huỷ trước cửa sổ. Chưa thử trường hợp mở cửa sổ thất bại giữa chừng.
- Toàn bộ số ở mục 4.
- Tìm kiếm trên web không dùng được khi soạn ADR này. Vì vậy chưa đối chiếu danh sách lỗi đã biết của AccessKit với Narrator và NVDA; A0 phải làm việc đó.

## 9. Bổ sung 2026-12-25

**Trạng thái: Chấp nhận 2026-12-25: chủ dự án giao Opus soát, chấp nhận.**

Đối chiếu lại với engine `fe7ee82e`, macon-ui `e18df76` (`origin/main`) và mã nguồn AccessKit ở đúng các bản nêu trên. Vẫn là **đọc mã, chưa chạy**.
Các quyết định ở mục 2 còn đúng với mã hiện tại; những chỗ dưới đây là thiếu hoặc nói chưa đủ.

### 9.1 Bẫy của AccessKit chưa ghi ở mục 1.3

**F10–F18 là đọc mã, chưa chạy, và lần soát 2026-12-25 không kiểm được chúng** (người soát không có mã AccessKit). Coi mỗi dòng là một điều A0 phải thử; thử ra khác thì sửa bảng này trước A1.

| # | Đọc được | Engine hoặc macon-ui phải làm |
|---|---|---|
| F10 | Hàm xử lý thông điệp là `extern "system"`. Panic ở trong đó (F1, F2) **làm sập cả tiến trình**, `catch_unwind` của engine không đỡ được | Cây chưa kiểm không bao giờ được tới AccessKit. Ca thử F2 của A0 phải xem mã thoát của tiến trình |
| F11 | `QueuedEvents::raise` gọi `.unwrap()` trên kết quả của Windows: Windows báo lỗi là **panic** ở luồng vòng lặp | A0 thử phát sự kiện khi đang đóng cửa sổ và khi trình đọc vừa bị tắt đột ngột |
| F12 | Node vai trò `Label` lấy tên từ `value`, không từ `label` | Phần đổi sang AccessKit đặt chữ của `AccessRole::Label` vào `value`; nếu không, nhãn đọc ra rỗng |
| F13 | Hành động chỉ có khi node **khai** nó; focus cũng vậy (`Action::Focus`) | Widget bấm được phải khai `Press`, widget focus được phải khai `Focus`. Test cây của từng widget kiểm điều này |
| F14 | Mục danh sách, tab có trạng thái chọn thì chỉ có "chọn", không có "nhấn". Chọn mục **đang được chọn** thì không gửi gì | Mục phải khai `Press`. Giới hạn đã biết: trình đọc không "nhấn lại" được mục đang chọn qua UIA, phải dùng Enter |
| F15 | `MenuItem` mà đặt trạng thái chọn thì mất "nhấn" và cũng không có "chọn": **không bấm được bằng cách nào** | Không đặt trạng thái chọn cho `MenuItem`; mục của `Select` dùng `ListItem` |
| F16 | Mục chọn một (`RadioButton`) lấy trạng thái từ `toggled`, không từ `selected` | Phần đổi sang AccessKit lo; ứng dụng chỉ thấy một kiểu trạng thái |
| F17 | Cha đặt `clips_children` thì con nằm ngoài khung **bị bỏ khỏi cây**, chỉ trừ con sát mép | Không đặt cờ này cho `ScrollView` và `ScrollRow`, nếu không câu "con ngoài vùng nhìn vẫn có trong cây" ở QĐ-8 sai |
| F18 | Tổng số mục đọc từ node **cha**, thứ tự đọc từ node con và đếm từ 0 | Danh sách ảo đặt tổng ở `List`, thứ tự ở từng mục |

F10 làm kiểm hợp lệ (QĐ-6) thành điều bắt buộc về an toàn, không chỉ là tiện cho người viết ứng dụng.

### 9.2 Widget macon-ui có thêm sau mốc `410129e`

Bảng QĐ-8 thiếu các widget sau. Bổ sung:

| Widget | Vai trò | Tên | Trạng thái, hành động | Gói |
|---|---|---|---|---|
| `Switch` | `Switch` | nhãn | Bật, tắt; nhấn | A3 |
| `RadioGroup` | `RadioGroup` | tên ứng dụng đặt | Con: các `Radio`. Focus báo ở **mục hiện tại**, như danh sách | A3 |
| `Radio` | `RadioButton` | nhãn | Đang chọn, thứ mấy trên tổng; nhấn | A3 |
| `Popup` | `Group` | tên ứng dụng đặt | Như `Modal`: phần bên dưới không có trong cây khi đang mở. Đóng vẫn bằng Esc | A3 |
| `Menu` | `Menu`, mục là `MenuItem` | tên ứng dụng đặt; nhãn mục | Nhấn; vô hiệu. Đường ngăn bỏ khỏi cây | A3 |
| `Select` | nút là `ComboBox`; menu là `List` và `ListItem` | tên ứng dụng đặt; giá trị là lựa chọn hiện tại, **không** gồm dấu ▾ | Mở/thu | A3 |
| `Slider` | `Slider` | tên ứng dụng đặt | Giá trị số, nhỏ nhất, lớn nhất, bước; `SetNumericValue` | A5 |
| `ProgressBar` | `ProgressIndicator` | tên ứng dụng đặt | Giá trị số, chỉ đọc | A5 |
| `Element::tooltip` | không có node | — | Chữ thành **mô tả** của phần tử mang nó, kể cả khi chưa hiện | A3 |

- **Vì sao `Popup` và `Menu` phải ở A3:** mở ra là focus vào bên trong. Thiếu node thì trình đọc mất focus, tệ hơn là đọc thiếu tên. `Slider` và `ProgressBar` ở A5, nhưng từ A3 đã có node `Group` mang tên, cùng quy tắc với Q4.
- **`match` trên `ElementKind` là chưa đủ.** `Menu` dựng từ `Popup`, `ScrollView` và `List`; nút của `Select` là một `Button` thường. Nhìn `ElementKind` không phân biệt được chúng. macon-ui cần một **vai trò gắn thêm** trên `Element`, chỉ dùng trong crate, do `Element::menu`, `Select::button` và `Select::menu` đặt.
- **`AccessRole` thêm:** `Switch`, `RadioGroup`, `RadioButton`, `Menu`, `MenuItem`, `ComboBox`, `Slider`, `ProgressIndicator`. Enum là `#[non_exhaustive]` và chưa có trong mã, nên thêm lúc này không phá gì.

### 9.3 Luồng và vòng lặp `winit` 0.30

| Việc | Luồng | Cách làm |
|---|---|---|
| Gắn, gỡ, đưa cây, phát sự kiện | Luồng vòng lặp | `SubclassingAdapter` không `Send`, trình biên dịch giữ điều này |
| Trình đọc hỏi cây lần đầu | Luồng vòng lặp, **bên trong** hàm xử lý thông điệp | Chỉ đặt một bit ở `Proxy` rồi trả `None`. Không gọi `App`, không gọi cửa sổ |
| Trình đọc đọc node | Có thể là luồng của UIA | AccessKit tự khoá; engine không tham gia |
| Trình đọc yêu cầu hành động | Có thể là luồng của UIA | Xếp hàng rồi đặt bit; `App` nhận ở luồng vòng lặp |

- `Proxy` đang dùng 4 trên 8 bit, nên đủ chỗ. `drain_proxy` không xoá bit khi chưa có cửa sổ, nên yêu cầu tới sớm không mất.
- Khi menu hệ thống mở hay cửa sổ đang bị kéo, engine vẫn xử lý `Proxy` qua `user_event` (`serve_message`). Hành động của trình đọc vì vậy vẫn tới. Suy từ mã, A2 phải có test.
- `HWND` lấy qua `winit::raw_window_handle`, đã bật sẵn (`rwh_06`): không thêm phụ thuộc nào ngoài bốn crate ở QĐ-2. Nâng `winit` sau này chỉ đụng chỗ lấy `HWND`.
- **Thứ tự huỷ** (câu hỏi ở mục 8): đọc mã thấy bộ nối chịu được cả hai thứ tự, vì nó ghi nhớ lúc cửa sổ đã bị huỷ. Đặt nó **trước** `window` trong `Gfx` để được thả trước. `Gfx::drop` ẩn cửa sổ khi bộ nối còn sống, và lúc đó có thể có sự kiện focus: A0 thử (F11).

### 9.4 Cửa sổ tự vẽ thanh tiêu đề

- `WindowFrame::Custom` không cần đường riêng: nút thu nhỏ, phóng to, đóng là node `Button` do ứng dụng đưa.
- Nút phóng to phải **đổi tên** theo `PlatformEvent::MaximizedChanged` ("Phóng to" thành "Khôi phục").
- Vùng kéo cửa sổ không có node. Alt+Space và Win+mũi tên do Windows lo, vẫn dùng được không cần chuột.
- Dải đổi cỡ 4 dp ở mép không ảnh hưởng: hành động của trình đọc không đi qua toạ độ chuột.
- Tên cửa sổ lấy từ tiêu đề đặt ở `WindowConfig` và `Context::set_title`. Node gốc mang cùng tên; engine tự điền, ứng dụng không phải lặp lại.

### 9.5 Nền sau Windows

Kiểu dữ liệu ở mục 3 không nhắc Windows, nên nền sau chỉ thêm một bộ nối trong `platform/`. Số bản dưới đây đọc từ manifest của `accesskit_winit` 0.34.3; **chưa đọc mã các bộ nối này**.

| Nền | Đường đi | Điều phải trả lời trước |
|---|---|---|
| Linux | `accesskit_unix` 0.24.2 (AT-SPI qua D-Bus) | Kéo thêm bộ chạy bất đồng bộ: số crate, giấy phép |
| macOS | `accesskit_macos` 0.27.3 | Cần máy Mac để kiểm bằng VoiceOver |
| Android | `accesskit_android` 0.10.0 | Có dùng được với `NativeActivity` không; kiểm bằng TalkBack |
| iOS | `accesskit_ios` 0.3.0 | Còn mới; iOS của engine chưa chạy lần nào |
| Web | Không có bộ nối AccessKit trong danh sách trên. Phải dựng phần tử DOM ẩn có ARIA | ADR riêng (ADR 0018 QĐ-8) |

Trên các nền này `accessibility_active()` là `false`: không lỗi, chỉ không bật.

### 9.6 Đã cân nhắc và loại thêm

| Phương án | Vì sao loại |
|---|---|
| Engine giữ cây widget và tự suy vai trò | Engine không biết widget (ADR 0009); suy từ hình vẽ thì đoán sai |
| macon-ui nối thẳng AccessKit, bỏ qua engine | macon-ui phải biết `HWND` và gắn trước khi cửa sổ hiện, mà cửa sổ do engine tạo và hiện |
| Lộ kiểu AccessKit ở API công khai | Mỗi lần AccessKit đổi bản `0.x` là phá API của engine |
| Gửi cây ở mỗi khung | Đứng yên vẫn tốn; cửa sổ thu nhỏ không có khung nào nên cây sẽ cũ |
| Gửi từng phần thay đổi | Hai bên dễ lệch nhau, mà cây lệch là sập (F1, F10). Để dành khi số đo đòi |

## Lịch sử

- 2026-12-23: Đề xuất, soạn trên engine `cc482810` cho issue #293.
- 2026-12-24: Chấp nhận (Opus quyết theo ủy quyền chủ dự án 2026-12-24). Sửa theo review: hành động khớp thứ bộ nối Windows thật sự phát, thêm `SetNumericValue` (F9, QĐ-9); cách bật và đọc cây khi chạy headless (QĐ-12); bảng widget theo macon-ui `410129e` (QĐ-8); ghi công đủ ba crate (QĐ-3); đủ các thông điệp mượn `RefCell` và ca thử A0 (F2). Ghi các quyết Q1–Q6 (mục 7).
- 2026-12-25: Thêm phần tóm tắt và mục 9 (lúc đó là đề nghị), đối chiếu với engine `fe7ee82e` và macon-ui `e18df76`. Không đổi ý nghĩa mục 1–8. Kế hoạch bước nhỏ ở `changes/WP-A11Y.md`.
- 2026-12-25: Mục 9 được chấp nhận (chủ dự án giao Opus soát, chấp nhận). Sửa Q5 và hàng A0: A0.1–A0.3 làm trước, sau việc Beta; A0.4 và API công khai chờ người nghe. Ghi rõ F10–F18 là đọc mã, A0 phải thử.
