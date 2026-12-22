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
- Ở headless, kịch bản do người viết test quyết định và được phát nguyên văn: `type_text` đặt `text` đúng như đường cửa sổ; kịch bản tự dựng (`PlatformEvent::with_text`) mà đường cửa sổ không thể phát thì bị từ chối bằng lỗi (mục "Headless", "Quy tắc hợp lệ"), không bị sửa.
- Đổi hành vi nhỏ cho test so sánh: lần nhấn do `InputScript::type_text` sinh có `text: Some(..)`, nên không còn `==` với `PlatformEvent::key(..)` (có `None`); so với `PlatformEvent::key(..).with_text(..)`.

## Headless

Nguyên tắc: kịch bản là NGUYÊN VĂN những gì app nhận. Headless không sửa, không bỏ, không gán nguồn cho sự kiện nào. Thay vào đó nó KIỂM: kịch bản chỉ hợp lệ khi chuỗi sự kiện của nó là chuỗi mà đường cửa sổ thật sự có thể phát; ngược lại `HeadlessRunner::run` trả `Error::InvalidEvent` nêu vị trí sự kiện (đếm từ 0 theo thứ tự phát của kịch bản), không bỏ gì im lặng. Kiểm sau khi mọi mốc đã qua `checked_add`, nên kịch bản có mốc tràn vẫn là `Error::Budget` như trước; kiểm trước khi dựng `TextSystem`, nên không phụ thuộc font.

(Bản sửa trước, `drop_deduplicated_commits`, chạy lại `TextDedup` để BỎ commit trùng khỏi kịch bản. Nó phải đoán nguồn của từng `TextInput` từ kịch bản và lệch đường cửa sổ theo nhiều cách: commit IME ngay sau phím bị nhận là chữ của phím, chuỗi commit-phím-lặp-commit, bỏ qua lỗi tràn mốc, nhận `Ctrl+C` có `text`, và `Timer` chen giữa `Key` và `TextInput` (Codex textsrc-r2). Đã bỏ.)

- `InputScript::type_text`: lần nhấn sinh chữ có `text: Some(ký tự)`, rồi `TextInput`, rồi lần nhả (`text: None`), cùng mốc.
- `InputScript::with_ime_commit(at, text)`: thêm `TextInput(text)` và đánh dấu NỘI BỘ là commit IME (cờ trong dữ liệu của `InputScript`; app vẫn nhận `PlatformEvent::TextInput` trần). Dấu này chỉ dùng để kiểm: commit không bao giờ là chữ của phím.
- `PlatformEvent::with_text(text)`: đặt `text` cho `Key` tổng hợp; sự kiện khác trả nguyên.

### Quy tắc hợp lệ

- **(a) Cặp phím/chữ.** `Key` nhấn có `text: Some(t)` phải được theo NGAY bởi `TextInput(t)` thêm bằng `with`/`push` (không phải `with_ime_commit`), cùng mốc, không sự kiện kịch bản nào chen giữa. `TextInput` đó là chữ của phím.
- **(b) Commit bị nuốt.** Commit IME (`with_ime_commit`) mà `TextDedup` của đường cửa sổ sẽ bỏ (cùng chuỗi với chữ của phím vừa tới, chưa qua lần nhả) bị TỪ CHỐI: bỏ commit, hoặc đổi thứ tự hay chuỗi. Định nghĩa "đường cửa sổ phát được" ở đây: mỗi sự kiện kịch bản ứng với MỘT sự kiện nền tảng mà app nhận, và kịch bản không ngầm chứa commit bị nuốt (app không nhận nó, nên không có sự kiện kịch bản nào ứng với nó). Hệ quả: `K(a, a)`, `TI(a)`, `C(a)` bị từ chối dù đường cửa sổ phát được đúng chuỗi app nhận đó khi IME commit "a" HAI lần liền (lần đầu bị nuốt). Chọn vậy vì người viết kịch bản đó gần như chắc chắn tưởng commit duy nhất của mình được phát; muốn diễn tả commit kép thì không có cách (và không cần: app nhận y như kịch bản `K(a, a)`, `TI(a)`, rồi một commit `a` sau lần nhả). Test vét cạn (dưới) phát hiện chỗ này: nó đối chiếu với các chuỗi winit không có commit bị nuốt.
- **(c) Bộ lọc chữ của phím.** `Key` chỉ được có `text` khi qua đúng bộ lọc của đường cửa sổ (`runtime::input::key_text_allowed`, dùng chung cho `platform/input.rs` và `InputScript::push`): lần nhấn, chuỗi không rỗng, không ký tự điều khiển, không phải phím tắt (Ctrl không kèm Alt, Alt không kèm Ctrl trừ trên macOS, hay Logo); Ctrl+Alt giữ chữ vì AltGr được báo như vậy. `push` từ chối ngay.
- **(d) Khử trùng.** Kiểm bằng cách chạy LẠI `TextDedup` của đường cửa sổ như bộ KIỂM, so với `text` đã khai, không sửa kịch bản: lần nhấn có `text` là `accept_key`, `TextInput` không phải chữ của phím (commit, hay `TextInput` trần không ngay sau `Key` báo nó) là `accept_ime`, lần nhả là `key_released`. `TextDedup` sẽ nuốt chữ mà kịch bản khai là có (`text: Some` hay `TextInput` độc lập) thì lỗi. Lần nhấn `text: None` là mơ hồ: nền tảng có thể không có chữ (trạng thái giữ nguyên) hoặc chữ đã bị khử trùng (trạng thái về rỗng); bộ kiểm giữ cả hai khả năng (tối đa hai trạng thái) và chỉ báo lỗi khi KHÔNG khả năng nào khớp. Khả năng "chữ đã bị khử trùng" chỉ có khi chữ đó CÓ THỂ qua bộ lọc (c) với phím bổ trợ của chính lần nhấn (`headless::press_may_carry_text`, dùng `key_text_allowed`), vì đường cửa sổ chỉ gọi `accept_key` sau bộ lọc: lần nhấn `text: None` với Ctrl (không Alt), Alt (không Ctrl; trừ macOS) hay Logo, hoặc với phím có tên khác `Space` (mũi tên, `Enter`, ...), giữ nguyên trạng thái; AltGr (Ctrl+Alt), phím ký tự hay `Unidentified` thì có thể đưa về rỗng. Vd. commit `a`, Ctrl+C (`text: None`), rồi `a` có chữ: đường cửa sổ bỏ chữ `a` (trạng thái vẫn còn commit), nên kịch bản đó lỗi (d). Lặp phím cùng chữ (cùng nguồn) luôn hợp lệ.

Driver: `Key` có `text` và `TextInput` của nó được phát trong CÙNG một bước (như `dispatch_in_order` của đường cửa sổ): chỉ phản hồi `ClipboardText` của chính `Key` chen giữa; app gọi `exit` thì `TextInput` không được phát. Kiểm chứng (đọc `Driver::next`): trước bản này, hai sự kiện kịch bản cùng mốc liền kề KHÔNG được bảo đảm liền nhau: hẹn `set_timer_at`/`request_redraw_at` vào quá khứ đặt trong callback của `Key` có mốc nhỏ hơn mốc của `TextInput`, nên `Timer`/`RedrawRequested` được phát giữa hai sự kiện. Nay cặp phím/chữ không thể bị chen; các sự kiện kịch bản khác cùng mốc vẫn theo "Thứ tự phát" (mỗi bước một việc). Người viết vẫn có thể đặt sự kiện khác vào giữa một `Key` KHÔNG chữ và một `TextInput` (vd. `with_ime_commit` ở mốc sau, hẹn giờ của app tới trước): `TextInput` đó là văn bản độc lập, đúng như quy tắc nguồn.

### Bảng: chuỗi kịch bản -> đường cửa sổ -> headless

"Cửa sổ" là những gì app nhận khi winit phát chuỗi tương ứng (`KeyboardInput` có `KeyEvent.text`, `Ime::Commit`), chạy qua đúng `input::keyboard_events` và `ime_commit_event`. `K(a, t)` là `Key` nhấn phím `a` có `text: t`; `K↑` là lần nhả; `TI` là `TextInput` trần; `C` là `with_ime_commit`. Cùng mốc trừ khi ghi khác.

| # | Đường cửa sổ (winit) | App nhận trên cửa sổ | Kịch bản headless | Headless | Test |
|---|---|---|---|---|---|
| 1 | phím `a` (text `a`), `Commit(a)` | `K(a, a)`, `TI(a)` (commit bị nuốt) | `K(a, a)`, `TI(a)` | hợp lệ | `platform`: `key_text_then_the_same_ime_commit_arrives_once_from_the_key`, `headless_text_checks_accept_exactly_what_the_window_path_emits`; `headless`: `text_rules_accept_only_sequences_the_window_path_can_emit` |
| 1' | (không có) | | `K(a, a)`, `TI(a)`, `C(a)` | Error (b), chỉ số 2 | `headless`: `text_rules_accept_only_sequences_the_window_path_can_emit`, `invalid_text_scripts_fail_before_any_event_is_delivered`; tích hợp: `scripts_the_window_path_cannot_emit_are_rejected_before_any_event` |
| 1'' | (không có) | | `K(a, a)`, `C(a)` (r2 mục 1) | Error (b), chỉ số 1 | `headless`: `text_rules_accept_only_sequences_the_window_path_can_emit` |
| 2 | `Commit(a)`, phím `a` (text `a`) | `TI(a)`, `K(a, None)` | `C(a)`, `K(a, None)`, `K↑` | hợp lệ | `platform`: `ime_commit_then_the_same_key_text_arrives_once_as_independent_text`, `headless_text_checks_accept_exactly_what_the_window_path_emits`; `headless`: `valid_text_scripts_reach_the_app_verbatim` |
| 2' | (không có) | | `C(a)`, `K(a, a)`, `TI(a)` | Error (d), chỉ số 1 | `headless`: `text_rules_accept_only_sequences_the_window_path_can_emit` |
| 3 | phím `a` (text `a`), `Commit(ấ)` | `K(a, a)`, `TI(a)`, `TI(ấ)` | `K(a, a)`, `TI(a)`, `C(ấ)` | hợp lệ | `platform`: `a_different_ime_commit_right_after_key_text_is_independent_text`; `headless`: `valid_text_scripts_reach_the_app_verbatim` |
| 3' | phím chốt chữ (`Process`, không text), `Commit(ấ)` | `K(Unidentified, None)`, `TI(ấ)` | `K(Unidentified, None)`, `C(ấ)`, `K↑` | hợp lệ, `TI(ấ)` độc lập | `platform`: `ime_commit_right_after_a_textless_ime_key_is_independent_text`; `headless`: `valid_text_scripts_reach_the_app_verbatim` |
| 4 | phím `a` (text `a`), lặp `a` (text `a`), `Commit(a)` | `K(a, a)`, `TI(a)`, `K(a lặp, a)`, `TI(a)` | như cột trước | hợp lệ (lặp cùng nguồn) | `platform`: `repeated_key_text_then_the_same_commit_keeps_both_keys_and_drops_the_commit`; `headless`: `text_rules_accept_only_sequences_the_window_path_can_emit`, `valid_text_scripts_reach_the_app_verbatim` |
| 4' | (không có) | | 4 thêm `C(a)` cuối | Error (b), chỉ số 4 | `headless`: `text_rules_accept_only_sequences_the_window_path_can_emit` |
| 4'' | `Commit(a)`, phím `a` (text `a`), lặp `a` (text `a`), `Commit(a)` (r2 mục 2) | `TI(a)`, `K(a, None)`, `K(a lặp, a)`, `TI(a)` | như cột trước | hợp lệ (lần nhấn `None` có thể đã bị khử trùng) | `platform`: `headless_text_checks_accept_exactly_what_the_window_path_emits`; `headless`: `text_rules_accept_only_sequences_the_window_path_can_emit` |
| 4''' | (không có) | | 4'' thêm `C(a)` cuối | Error (b), chỉ số 4 | `headless`: `text_rules_accept_only_sequences_the_window_path_can_emit` |
| 5 | phím `a` (text `a`) rồi `Timer`: `TI(a)` không thể đi sau `Timer` (cùng callback winit) | `K(a, a)`, `TI(a)`, `Timer` | `K(a, a)` 10 ms, `TI(a)` 10 ms; app hẹn `set_timer_at` vào quá khứ trong `Key` | hợp lệ; app nhận `K`, `TI`, rồi `Timer` | `headless`: `key_text_and_its_text_input_are_delivered_in_one_step` |
| 5' | (không có) | | `K(a, a)` 10 ms, `TI(a)` 20 ms (hẹn giờ 15 ms của app) | Error (a), chỉ số 0 | `headless`: `text_rules_accept_only_sequences_the_window_path_can_emit` |
| 5'' | phím không chữ rồi `Commit(a)` sau một `Timer` | `K(a, None)`, `Timer`, `TI(a)` | `K(a, None)` 10 ms, `C(a)` 20 ms | hợp lệ; `TI(a)` độc lập | `headless`: `text_rules_accept_only_sequences_the_window_path_can_emit` |
| 6 | `Ctrl+C` (text `c`) | `K(c, None)` (không `TI`) | `K(c, Ctrl)` `.with_text("c")` | `push`: Error (c) | `platform`: `shortcut_text_never_reaches_the_app`; `runtime::input`: `key_text_filters_controls_and_shortcuts`; `headless`: `key_text_the_window_path_never_emits_is_rejected` |
| 6' | Logo+a (text `a`); Ctrl+Alt+e (AltGr, text `€`) | `K(a, None)`; `K(e, €)`, `TI(€)` | `.with_text` tương ứng | Logo: Error (c); Ctrl+Alt: hợp lệ | như hàng 6 |
| 7 | (không có) | | `K(a, a)`, `TI(a)` 10 ms, `C(a)` ở `Duration::MAX` | `Error::Budget` (tràn mốc), không phải Error (b) | `headless`: `an_overflowing_mark_is_a_budget_error_even_on_a_swallowed_commit` |
| 7' | `Commit(a)`, `Ctrl+C` (text `c`, bị lọc), phím `a` (text `a`) | `TI(a)`, `K(c, None)`, `K(a, None)` (chữ `a` bị bỏ vì trạng thái còn commit) | `C(a)`, `K(c, Ctrl, None)`, `K(a, a)`, `TI(a)` | Error (d), chỉ số 2 (tương tự Logo, mũi tên; AltGr `text: None` hợp lệ vì có thể là chữ đã bị khử trùng) | `platform`: `headless_text_checks_follow_the_window_path_through_shortcuts_and_non_text_keys` |
| 8 | gõ `ab` không IME | `K(a, a)`, `TI(a)`, `K↑`, `K(b, b)`, `TI(b)`, `K↑` | `type_text(.., "ab", ..)` | hợp lệ | `platform`: `keyboard_input_reaches_the_app_with_the_winit_physical_key`; `headless`: `text_rules_accept_only_sequences_the_window_path_can_emit`, `type_text_is_delivered_as_key_text_key` |
| 8' | (không có) | | `C(a)`, rồi `type_text(.., "a", ..)` trước lần nhả nào | Error (d), chỉ số 1 | `headless`: `text_rules_accept_only_sequences_the_window_path_can_emit` |

Hàng "(không có)": đường cửa sổ không thể phát chuỗi đó, nên headless từ chối. `headless_text_checks_accept_exactly_what_the_window_path_emits` (trong `platform`) đối chiếu HAI chiều: vét cạn mọi chuỗi winit tới 4 bước không có commit bị nuốt (nhấn "a" có chữ, phím IME không chữ, nhả, commit "a", commit "ấ"; mỗi bước phát ít nhất một sự kiện nên 4 bước là đủ) qua đúng `input::keyboard_events` và `ime_commit_event`, ghi lại những gì app nhận kèm nguồn thật; rồi với mọi kịch bản tới 4 sự kiện cùng mốc (1555 kịch bản; chữ của phím bằng `with`, commit bằng `with_ime_commit`), bộ kiểm của headless nhận kịch bản khi và chỉ khi đường cửa sổ phát được đúng chuỗi đó. Các hàng có mốc khác nhau, lặp phím, `type_text` và tràn mốc nằm ở test bảng của `headless`.

## Chưa kiểm

- Thứ tự thật trên Windows 11 với IME thật (bộ gõ tiếng Việt Telex của Windows, IME Nhật) giữa `Ime::Commit` và `KeyboardInput` của phím chốt chữ, và giá trị `KeyEvent.text` của phím đó. Quy tắc trên đúng cho MỌI thứ tự (bảng trên), nên đây là kiểm tay để biết thứ tự nào xảy ra, không phải điều kiện đúng của API. Thủ tục: `docs/SDK.md`, mục "Cần kiểm tay" (ví dụ `input` in mọi sự kiện, kể cả `text`).
- macOS/Linux (X11, Wayland): chưa thử IME thật.
