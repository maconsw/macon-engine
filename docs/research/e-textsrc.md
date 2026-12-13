# Nguồn của `TextInput` (E-TEXTSRC)

- **Trạng thái: đã làm, cộng thêm, không phá API.** Chọn phương án (b): trường `text: Option<String>` trên biến thể `PlatformEvent::Key` (vốn `#[non_exhaustive]`). Thứ tự thật giữa `Ime::Commit` và `KeyboardInput` của phím chốt chữ trên Windows **chưa kiểm** trên máy thật (mục "Chưa kiểm").
- Nguồn yêu cầu: macon-ui `changes/U6.md`, mục `E-TEXTSRC` (Codex u6-r4, u6-r5). Không phải ADR mới: ADR 0016 không quyết định gì về nguồn hay khử trùng của `TextInput` (IME ở ADR chỉ có mục 1.4 và QĐ-13 bật/tắt IME), và thay đổi ở đây không đụng các quyết định đó.

## Vấn đề

Engine phát chữ từ hai nguồn dưới cùng một biến thể `PlatformEvent::TextInput(String)`:

- `KeyEvent.text` của một lần nhấn phím, phát ngay sau `Key` trong cùng callback của winit (`platform/input.rs`, `keyboard_events`);
- `Ime::Commit` của IME, phát như một sự kiện riêng (`platform/mod.rs`, nhánh `WindowEvent::Ime(Ime::Commit)`).

`TextDedup` (`runtime/input.rs`) bỏ chuỗi thứ hai khi hai nguồn KHÁC nhau báo cùng một chuỗi liên tiếp, nên mỗi lần gõ chỉ tới một lần. Nhưng app không biết chuỗi đã tới thuộc nguồn nào. Lớp UI (macon-ui `keyboard.rs`) phải đoán theo thứ tự: `TextInput` tới ngay sau một lần nhấn "có thể sinh chữ" (`may_produce_text`: phím ký tự, Space, `Key::Unidentified`) được coi là chữ của lần nhấn đó và đi theo đích của nó. Kịch bản sai đã biết: trên Windows phím chốt chữ của IME tới dưới dạng `Key::Unidentified` không chữ (`VK_PROCESSKEY`), rồi `Ime::Commit("ấ")` tới ngay sau; nếu lần nhấn bị nuốt (nút đang focus, `Ui::on_key` trả `Handled`), UI bỏ luôn commit, dù commit là văn bản độc lập lẽ ra tới widget đang focus.

## Quyết định: (b) `Key::text`

`PlatformEvent::Key` có thêm trường `text: Option<String>`: văn bản mà CHÍNH lần nhấn này sinh ra, sau bộ lọc `key_text` và sau `TextDedup`.

- `Some(t)`: engine phát `TextInput(t)` ngay sau `Key` này. Trên đường cửa sổ chỉ phản hồi `ClipboardText` của chính `Key` đó có thể chen giữa (`dispatch_follow_ups`; `Frame` chỉ theo sau `RedrawRequested`); app gọi `exit` thì `TextInput` không được phát (`dispatch_in_order`).
- `None`: không có `TextInput` nào thuộc lần nhấn này: lần nhả, phím không sinh chữ, phím tắt, phím IME đang xử lý, hoặc phím có chữ trùng một commit IME vừa tới (chữ đó đã tới trước dưới dạng `TextInput` độc lập).

Quy tắc cho app (ghi ở tài liệu `PlatformEvent::TextInput`, có doctest): `TextInput(t)` là chữ của phím khi và chỉ khi nó tới ngay sau một `Key` nhấn có `text == Some(t)` (không tính `ClipboardText`); mọi `TextInput` khác là văn bản độc lập (IME commit, hay `TextInput` mà kịch bản headless đưa thẳng vào).

Ba thứ tự trên đường cửa sổ (test `platform/mod.rs`, chạy qua đúng `input::keyboard_events` và `ime_commit_event` mà `Runner::window_event` dùng):

| Thứ tự winit | App nhận | Nguồn |
|---|---|---|
| `KeyboardInput(Process, không text)`, `Ime::Commit("ấ")` | `Key { key: Unidentified, text: None }`, `TextInput("ấ")` | độc lập |
| `KeyboardInput("ê", text "ê")`, `Ime::Commit("ê")` | `Key { text: Some("ê") }`, `TextInput("ê")`; commit bị bỏ | phím |
| `Ime::Commit("ê")`, `KeyboardInput("ê", text "ê")` | `TextInput("ê")`, `Key { text: None }`; chữ của phím bị bỏ | độc lập |
| `KeyboardInput("a", text "a")`, `Ime::Commit("ấ")` | `Key { text: Some("a") }`, `TextInput("a")`, `TextInput("ấ")` | phím, rồi độc lập |

Với lớp UI: ô văn bản chỉ nạp khi lần nhấn có `text.is_some()` (thay `may_produce_text`), và `TextInput` chỉ lấy ô khi chuỗi bằng `text`. Kịch bản sai ở trên hết sai: lần nhấn `VK_PROCESSKEY` báo `None`, commit tới sau là độc lập và theo focus.

### Vì sao chọn (b)

- **Cộng thêm thật sự.** Biến thể `Key` đã `#[non_exhaustive]` (E-KEY-PHYS): ngoài crate không dựng bằng literal, pattern phải có `..`, nên thêm trường không làm vỡ mã nào biên dịch được hôm nay. `TextInput(String)` giữ nguyên.
- **Không nhân đôi, app cũ chạy y như cũ.** Luồng sự kiện không thêm sự kiện nào: cùng `Key`, cùng `TextInput`, cùng thứ tự, cùng khử trùng. App không đọc `text` thấy đúng hành vi trước.
- **Đúng chỗ thông tin sinh ra.** Engine biết lần gõ có chữ không đúng lúc dựng `Key` (sau `key_text` và `TextDedup`); trường này chỉ ghi lại điều đó thay vì để UI đoán lại bằng một bộ lọc chép tay (`may_produce_text`) có thể lệch với `key_text`.
- **Khớp mô hình UI đang có** (ô văn bản nạp ở lần nhấn, lấy ở `TextInput`): sửa UI là thay một điều kiện, không đổi máy trạng thái.

### Phương án đã loại

- **(a) Biến thể mới `TextInputFrom { text, source: TextSource::{Key, ImeCommit} }` phát CÙNG LÚC với `TextInput`.** Mỗi chuỗi xuất hiện hai lần trong luồng sự kiện: app nào xử lý cả hai (vd. thêm nhánh mới mà quên bỏ nhánh cũ) chèn chữ hai lần; mọi app mới phải nhớ bỏ qua `TextInput`, một cái bẫy vĩnh viễn. Hai sự kiện cũng thêm trạng thái giữa chúng (`exit` sau sự kiện đầu, phản hồi `ClipboardText` chen giữa), và kịch bản headless đưa thẳng `TextInput` sẽ thiếu bạn đồng hành. Loại.
- **(a') `TextInputFrom` THAY `TextInput` khi app bật cờ (cấu hình hay `Context`).** Không nhân đôi, nhưng có hai hình dạng cho cùng một sự kiện mãi mãi, thêm cờ ở cả `WindowConfig` lẫn headless, và lớp UI phải xử lý cả hai khi không kiểm soát được cờ. Bề mặt API lớn hơn nhu cầu. Loại.
- **Biến thể `ImeCommit(String)` thay `TextInput` cho chữ của IME.** App cũ có nhánh `_` sẽ âm thầm mất mọi chữ IME: đổi hành vi, phá ngầm. Loại.
- **Thêm trường nguồn vào `TextInput`.** `TextInput(String)` là biến thể tuple không `#[non_exhaustive]`: đổi thành `TextInput(String, TextSource)` hay `TextInput { .. }` làm vỡ mọi pattern `TextInput(t)`. Phá API. Loại.
- **Đọc nguồn qua `Context` (vd. `ctx.text_source()` trong lúc xử lý `TextInput`).** Thông tin nằm ngoài giá trị sự kiện: sự kiện được chuyển tiếp hay lưu lại (lớp UI chuyển cho widget, `Harness` ghi log, test so `PartialEq`) thì mất nguồn; thêm trạng thái theo từng sự kiện vào `Context`. Loại.

### Giới hạn của (b)

- Nguồn suy ra theo vị trí (`TextInput` ngay sau `Key` báo trước), không nằm trong chính `TextInput`. App phải nhớ chữ được báo trước như doctest của `TextInput`; engine bảo đảm điều kiện "ngay sau" trên đường cửa sổ (cùng callback winit, chỉ `ClipboardText` của chính `Key` chen giữa).
- Ở headless, kịch bản do người viết test quyết định: `type_text` đặt `text` đúng như đường cửa sổ, còn kịch bản tự dựng thì phải tự giữ quy tắc (dùng `PlatformEvent::with_text`). `InputScript::push` từ chối `Key` có `text` mà đường cửa sổ không bao giờ phát (lần nhả, chuỗi rỗng, ký tự điều khiển), nhưng không kiểm `TextInput` có theo sau hay không.
- Đổi hành vi nhỏ cho test so sánh: lần nhấn do `InputScript::type_text` sinh có `text: Some(..)`, nên không còn `==` với `PlatformEvent::key(..)` (có `None`); so với `PlatformEvent::key(..).with_text(..)`.

## Headless

- `InputScript::type_text`: lần nhấn sinh chữ có `text: Some(ký tự)`, rồi `TextInput`, rồi lần nhả (`text: None`).
- `InputScript::with_ime_commit(at, text)`: thêm `TextInput(text)` độc lập (không `Key` nào báo trước). Headless không có IME nhưng khử trùng như đường cửa sổ (`TextDedup`, một lượt khi nạp kịch bản vào bộ phát): commit cùng chuỗi với chữ của lần nhấn ngay trước, chưa qua lần nhả (cùng mốc hay khác mốc), bị bỏ; commit khác chuỗi hay sau lần nhả thì được phát. Hai thứ tự mô phỏng được (test `tests/headless_script.rs`): phím không chữ (`with_key`, `text: None`) rồi commit ngay sau, cùng mốc; và commit rồi phím có cùng chữ với `text: None` (như đường cửa sổ sau `TextDedup`).
- `PlatformEvent::with_text(text)`: đặt `text` cho `Key` tổng hợp; sự kiện khác trả nguyên.

## Chưa kiểm

- Thứ tự thật trên Windows 11 với IME thật (bộ gõ tiếng Việt Telex của Windows, IME Nhật) giữa `Ime::Commit` và `KeyboardInput` của phím chốt chữ, và giá trị `KeyEvent.text` của phím đó. Quy tắc trên đúng cho MỌI thứ tự (bảng trên), nên đây là kiểm tay để biết thứ tự nào xảy ra, không phải điều kiện đúng của API. Thủ tục: `docs/SDK.md`, mục "Cần kiểm tay" (ví dụ `input` in mọi sự kiện, kể cả `text`).
- macOS/Linux (X11, Wayland): chưa thử IME thật.
