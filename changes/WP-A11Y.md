# WP-A11Y: kế hoạch cây trợ năng (issue #293)

> 1. Mục tiêu: người khiếm thị dùng được ứng dụng Macon trên Windows bằng Narrator hoặc NVDA.
> 2. Thiết kế đã chấp nhận ở `docs/adr/0021-accessibility-tree.md`. Tệp này chia nó thành bước nhỏ, mỗi bước có test tự động.
> 3. Bước đầu là **A0**, một bản thử bỏ đi. Hỏng ở đây thì dừng, chưa mất gì.
> 4. Hai chỗ bắt buộc có người ngồi nghe: cuối A0 và A6. Bảng "bấm gì, nghe thấy gì" ở mục 3 và mục 7.
> 5. **Chưa có dòng mã nào.** Phần tự động (A0.1–A0.3) được làm trước, sau việc Beta. Từ A0.4 trở đi chờ người nghe (mục 1).

**Trạng thái: Chấp nhận 2026-12-25: chủ dự án giao Opus soát, chấp nhận** (mục 9 của ADR, và việc làm A0.1–A0.3 trước). A0.4 và API công khai (A1 trở đi) chờ người nghe. Mã bẫy F1–F18 và quyết định QĐ-n là của ADR 0021.

## 1. Việc còn chờ

| Ai trả lời | Câu hỏi | Chặn bước nào | Đề nghị |
|---|---|---|---|
| Chủ dự án | Ai ngồi nghe Narrator và NVDA, trên máy Windows nào? (Q5 của ADR) | A0.4 | Một người bất kỳ nghe được và làm theo bảng là đủ cho A0. Ở A6 nên mời thêm một người dùng trình đọc hằng ngày |
| PM | Build bản Windows ở đâu? Quy tắc hiện tại cấm build trên máy dev, và home1 không phải Windows | A0.1 | Chưa có |

## 2. A0 — thử trên nhánh bỏ đi

Không merge, không thêm API. Chương trình thử là một cửa sổ engine thật có ba thứ: nhãn "Xin chào", nút "Bấm thử", ô nhập "Họ tên" chứa
"Nguyễn Văn A". Bấm nút thì nhãn thành "Đã bấm 1 lần". Tab chuyển focus giữa nút và ô nhập. Có cờ `--custom-frame` để chạy với thanh tiêu đề tự vẽ,
khi đó có thêm nút "Đóng". Có cờ `--traps` để thêm các node thử bẫy F14–F18: danh sách có mục đang chọn, `MenuItem`, `RadioButton`, vùng cuộn có con nằm ngoài khung.

**Khi nào, ở đâu:** sau việc Beta. Không chạy trên máy RTX khi máy đó đang kiểm tay hoặc đang chạy soak 8 giờ.

**F10–F18 mới chỉ là đọc mã.** A0.1 và A0.2 phải thử từng bẫy và ghi "đúng" hay "sai" kèm điều quan sát được. Bẫy nào sai thì sửa mục 9.1 của ADR trước A1.

| Bước | Làm | Kiểm tự động | Đạt khi |
|---|---|---|---|
| A0.1 | Gắn bộ nối ngay sau `create_window`, trả lời `WM_GETOBJECT`, nhận hành động | `uia_check.ps1` (`System.Windows.Automation`): tìm cửa sổ, in cây, bấm nút, đọc lại nhãn, đọc chữ trong ô nhập | Thấy đủ ba node đúng tên và loại; sau khi bấm, nhãn là "Đã bấm 1 lần" (F12, F13). Script trả mã 0. Chạy lại với `--traps`: có kết quả cho từng bẫy F14–F18 |
| A0.2 | Đổi cây liên tục (60 lần mỗi giây) trong lúc script khác hỏi cây không ngừng | `uia_stress.ps1`: chuyển focus qua lại, đổi cỡ, thu nhỏ, mở và đóng menu hệ thống, tắt đột ngột tiến trình đang hỏi, đóng cửa sổ giữa lúc đang hỏi | Chương trình thoát với mã 0, không panic, không treo (F2, F11). Một lượt riêng cố ý đưa cây sai để xem tiến trình có sập như F10 nói không; lượt này không tính vào điều kiện mã 0 |
| A0.3 | Đo cỡ bản phát hành và thời gian mở cửa sổ, có và không có bộ nối | Lệnh đo giao PM chạy, không chạy trong phiên thường | Cỡ tăng không quá 1 MiB, thời gian mở thêm không quá 5 ms p95 (ADR mục 4). Vượt thì hỏi chủ dự án |
| A0.4 | **Người nghe**, theo mục 3 | Không thay được bằng máy | Mọi dòng "bắt buộc" đạt với cả hai trình đọc |

A0 cũng phải đọc danh sách lỗi đang mở của AccessKit liên quan tới Narrator và NVDA, và ghi lỗi nào chạm tới ta. Kết quả ghi vào
`docs/research/a11y-spike.md`, gồm cả bản Windows, Narrator và NVDA đã dùng.

**Không đạt:** A0.1 hoặc A0.2 hỏng thì tìm nguyên nhân trước, chưa gọi người nghe. A0.4 hỏng thì sửa ADR rồi mới làm tiếp.

## 3. Bảng kiểm tay A0.4

**Chuẩn bị**

- Narrator: bật và tắt bằng `Ctrl+Win+Enter`. Phím Narrator là `Caps Lock`.
- NVDA: bật bằng `Ctrl+Alt+N`, tắt bằng `Insert+Q`. Phím NVDA là `Insert`. Mở *Tools → Speech viewer*: cửa sổ này ghi lại mọi chữ NVDA đọc, chép vào kết quả.
- Trình đọc nói tiếng Anh hay tiếng Việt tuỳ giọng đã cài, và thứ tự từ có thể khác. Chỉ cần nghe đủ **các ý** trong cột "Phải nghe thấy".
- Chạy cả bảng hai lần: một lần Narrator, một lần NVDA. Không bật hai trình đọc cùng lúc.

| # | Bấm gì | Phải nghe thấy | Bắt buộc |
|---|---|---|---|
| 1 | Bật trình đọc trước, rồi mở chương trình thử | Tên cửa sổ | Có |
| 2 | `Tab` tới nút | "Bấm thử", là **nút** (button) | Có |
| 3 | `Space` | Nhãn trên màn hình đổi thành "Đã bấm 1 lần". Trình đọc có thể im lặng | Có |
| 4 | Đọc nhãn mà không dùng Tab. Narrator: `Caps Lock+←`. NVDA: `Insert+Numpad 4` | "Đã bấm 1 lần" | Có |
| 5 | Quay lại nút, bấm **bằng lệnh của trình đọc**. Narrator: `Caps Lock+Enter`. NVDA: `Insert+Numpad Enter` | Nhãn đổi thành "Đã bấm 2 lần" | Có |
| 6 | `Tab` tới ô nhập | "Họ tên", là **ô nhập** (edit), "Nguyễn Văn A" | Có |
| 7 | Trong ô nhập, bấm `→` vài lần | Từng chữ cái: "N", "g", "u", "y", "ễ" | Ghi lại, chưa bắt buộc |
| 8 | `Alt+Tab` sang chương trình khác rồi quay lại | Tên cửa sổ, rồi thứ đang focus | Có |
| 9 | Tắt trình đọc, mở chương trình thử, **rồi mới** bật trình đọc | Tên cửa sổ và thứ đang focus, không phải "không có gì" | Có |
| 10 | Kéo cửa sổ, đổi cỡ, mở menu `Alt+Space` rồi `Esc` | Chương trình không treo; `Tab` sau đó vẫn đọc đúng | Có |
| 11 | Chạy với `--custom-frame`, tới nút "Đóng" rồi bấm bằng lệnh của trình đọc | "Đóng", là nút; chương trình đóng lại | Có |

Mỗi dòng ghi: đạt hay không, và **nguyên văn** điều nghe được. "Hình như có đọc" là không đạt.

## 4. A1 — dữ liệu, trong engine (chỉ sau khi A0 đạt và API được chốt)

Không đụng Windows, không thêm phụ thuộc. Mọi test chạy trên cả Linux lẫn Windows. Mỗi bước là một commit xanh.

| Bước | Làm | Test tự động | Test phải đỏ khi |
|---|---|---|---|
| A1.1 | Module `accessibility`: `AccessNodeId`, `AccessRole`, `AccessNode`, `AccessTree`, `AccessAction` | Dựng rồi đọc lại; `Debug` của mọi kiểu không chứa tên hay giá trị | Đổi `Debug` viết tay thành `derive` |
| A1.2 | Kiểm hợp lệ | Mỗi lỗi một test: thiếu gốc, id trùng, con không tồn tại, hai cha, vòng, node mồ côi, focus lạ, số không hữu hạn, quá 10.000 node, quá 1 MiB chữ | Bỏ từng điều kiện một |
| A1.3 | So khác hai cây | Fuzz có seed: áp phần khác vào cây cũ phải ra đúng cây mới; hai cây giống nhau cho phần khác rỗng | Bỏ qua một trường khi so |
| A1.4 | `Context::accessibility_active`, `set_accessibility_tree`, hai `PlatformEvent`, `Error::InvalidAccessibilityTree` | Lần gọi cuối thắng; chưa bật thì bỏ qua và trả `Ok`; cây sai trả `Err` và cây cũ còn nguyên | Gán cây trước khi kiểm |
| A1.5 | Headless: `with_accessibility`, `run_with_accessibility`, `InputScript` | Đúng một `AccessibilityRequested` sau `Resized` đầu; kịch bản nhận `AccessibilityAction`, từ chối `AccessibilityRequested`; có hành động mà chưa bật thì lỗi | Phát mỗi khung; bỏ nhánh từ chối |
| A1.6 | Luật `check_boundaries.py`: `accesskit*` chỉ ở `platform/`, không ở chữ ký công khai | Test Python với mã mẫu vi phạm | Bỏ luật |

`engine_owned_name` (`headless.rs`) là `match` đầy đủ nên A1.4 sẽ không biên dịch cho tới khi khai hai sự kiện mới: đó là chủ ý.

## 5. A2 — nối Windows, trong engine

| Bước | Làm | Test tự động | Test phải đỏ khi |
|---|---|---|---|
| A2.1 | Thêm phụ thuộc dưới `cfg(windows)`, ghi công Chromium (QĐ-3) | `cargo deny check`; `cargo tree` cho Linux, web, Android, iOS không có `accesskit`; test nêu đủ hai dòng bản quyền | Chuyển phụ thuộc ra ngoài `cfg` |
| A2.2 | Hàm thuần đổi `AccessTree` sang `TreeUpdate` | Mỗi vai trò một ca, gồm F12, F13, F15, F16, F17, F18; đưa mọi cây hợp lệ do fuzz sinh vào `accesskit_consumer` mà không panic | Đặt chữ của nhãn vào `label`; đặt `clips_children` |
| A2.3 | Hàng đợi 64 hành động và bit mới ở `Proxy` | Nhiều luồng cùng gửi; đầy thì bỏ và đếm; vòng lặp đã đóng thì không panic; yêu cầu tới trước khi có cửa sổ không mất; hành động vẫn tới khi đang ở vòng lặp menu (dùng vòng lặp giả sẵn có) | Xoá bit khi chưa có cửa sổ |
| A2.4 | Gắn bộ nối vào `Gfx`, đưa cây, phát sự kiện | Vòng lặp giả: thứ tự gắn rồi mới hiện, dựng cây rồi mới giao, thả bộ nối trước cửa sổ; thu nhỏ hoặc mất GPU thì cây vẫn được gửi | Gắn sau `reveal_after`; gửi cây trong `RedrawRequested` |
| A2.5 | Ví dụ `accessibility_window` và đưa hai script của A0 vào `tools/` | `uia_check.ps1`, `uia_stress.ps1` trên ví dụ này | — |

**Chưa biết:** máy Windows của CI có phiên màn hình để chạy A2.5 không. Không có thì chạy script ở máy Windows thật trước mỗi bản phát hành, và ghi rõ
CI không kiểm phần đó.

## 6. A3–A5 — macon-ui

Test của mọi bước là ảnh chụp cây dạng chữ, không cần GPU hay cửa sổ. Bước đầu tiên là nâng `rev` của engine.

| Bước | Làm | Test tự động ngoài ảnh chụp cây |
|---|---|---|
| A3.1 | Bảng id `(WidgetId, phần)`, vai trò gắn thêm trên `Element`, `accessible_name`, `accessible_description` | Dựng lại `view` 1.000 lần: id giữ nguyên; gỡ rồi dựng lại: id mới |
| A3.2 | Gửi cây khi cần | Đếm: trợ năng tắt thì 0 node và 0 cấp phát; UI đứng yên thì 0 lần gửi |
| A3.3 | `Label`, `Button`, `Checkbox`, `Switch`, `Image`, `Canvas`, chú thích | Nhấn bằng hành động và nhấn bằng chuột cho cùng một thông điệp; widget vô hiệu thì không |
| A3.4 | `List`, `VirtualList`, `TabBar`, `RadioGroup` | Mũi tên thì focus trong cây đi theo mục; danh sách ảo 100.000 hàng chỉ có node của hàng đã dựng, tổng vẫn là 100.000 |
| A3.5 | `ScrollView`, `ScrollRow`, `Modal`, `Popup`, `Menu`, `Select` | Mở lớp phủ: phần bên dưới không còn trong cây; hành động tới muộn cho phần đó bị bỏ và đếm |
| A3.6 | Node `Group` cho `Table`, `Dock`, `SplitPane`, `Slider`, `ProgressBar` | Mọi biến thể `ElementKind` có một test; thêm biến thể mới mà quên thì không biên dịch |
| A4.1 | Ô nhập: giá trị, `TextRun`, con trỏ, vùng chọn | Ranh giới từ trùng `Ctrl+mũi tên` trên cùng bộ chuỗi; chữ Việt tổ hợp, emoji, grapheme trên 255 byte |
| A4.2 | `SetValue`, `SetSelection` | Qua cùng bộ lọc với chữ dán: vượt `max_len` bị cắt như nhau |
| A4.3 | `TextArea` lớn | Đo ở 1 MiB chữ rồi mới chốt trần (QĐ-10) |
| A5.1 | `Slider`, `ProgressBar`, `Splitter` | `SetNumericValue` ngoài khoảng bị kẹp; `NaN` bị bỏ |
| A5.2 | `Table`, `Dock` đầy đủ | Nút trong ô của bảng nhấn được bằng hành động |

Để đóng #293 cần A3 và A4. A5 không chặn (Q4 của ADR).

## 7. A6 — bảng kiểm tay cuối

Chạy trên thư viện mẫu của macon-ui, với cả Narrator và NVDA. Chuẩn bị và cách ghi như mục 3.

| # | Bấm gì | Phải nghe thấy |
|---|---|---|
| 1 | `Tab` từ đầu tới cuối cửa sổ | Mỗi điểm dừng: tên và loại. Không có "không tên", không có điểm im lặng |
| 2 | `Space` trên ô đánh dấu, rồi trên công tắc | Trạng thái mới: đã chọn / bỏ chọn, bật / tắt |
| 3 | `↓` `↑` trong danh sách 200 mục | Tên mục và vị trí, vd. "3 trên 200" |
| 4 | Chuyển tab trong thanh tab bằng bàn phím | Tên tab, đang chọn, thứ mấy |
| 5 | `↓` trong nhóm chọn một | Tên mục mới, đã chọn |
| 6 | Mở một ô chọn, `↓`, `Enter` | Tên ô và giá trị cũ; từng lựa chọn; khi đóng, giá trị mới |
| 7 | Mở menu, `↓` qua các mục, `Esc` | Tên từng mục, không đọc đường ngăn; đóng lại thì về nút đã mở nó |
| 8 | Mở hộp thoại, `Tab` vòng quanh, `Esc` | Tên hộp thoại; không lọt ra phần bên dưới; đóng lại thì về chỗ cũ |
| 9 | Trong ô nhập gõ "abc", `Backspace` | Từng chữ khi gõ; chữ vừa xoá |
| 10 | Trong ô nhập có sẵn câu: `←` `→`, `Ctrl+←` `Ctrl+→`, `Shift+→` | Từng chữ; từng từ; phần vừa được chọn |
| 11 | Gõ "Tiếng Việt" bằng bộ gõ của Windows, rồi bằng Unikey | Ghi **nguyên văn**. Đạt khi đọc lại ô (Narrator `Caps Lock+Tab`, NVDA `Insert+Tab`) nghe đúng "Tiếng Việt" |
| 12 | Trong ô nhiều dòng: `↓` `↑` | Cả dòng mới |
| 13 | Nút thu nhỏ, phóng to, đóng của thanh tiêu đề tự vẽ | Tên từng nút; sau khi phóng to, nút giữa đọc là "Khôi phục" |
| 14 | Đổi tỉ lệ màn hình sang 150 %, làm lại dòng 1 | Như dòng 1; khung sáng của Narrator ôm đúng widget |
| 15 | Bật trình đọc khi ứng dụng đã mở sẵn | Đọc được ngay, không cần mở lại ứng dụng |
| 16 | `Win+Ctrl+Shift+B` (khởi động lại trình điều khiển màn hình), rồi `Tab` | Vẫn đọc đúng; ứng dụng không đóng |

Dòng nào không đạt thì mở issue riêng kèm nguyên văn. Chỉ bỏ dòng "Không có cây trợ năng" trong `docs/RELEASE_NOTES.md` và sửa `docs/SDK.md` khi bảng này có kết
quả thật.

## 8. Chưa kiểm chứng

- Chưa chạy AccessKit với engine, chưa nghe Narrator hay NVDA lần nào. Cột "Phải nghe thấy" là **yêu cầu**, không phải điều đã quan sát.
- `Win+Ctrl+Shift+B` có làm engine mất GPU trên máy kiểm hay không: chưa thử. Không mất thì dòng 16 chỉ kiểm được rằng ứng dụng còn đọc được.
- Mọi con số trong tệp là trần đề nghị hoặc cỡ dữ liệu test, chưa đo.
