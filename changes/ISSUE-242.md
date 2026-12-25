# ISSUE-242: màn cảm ứng và bút trên Windows

Đường dẫn tính từ `crates/macon-engine/src/`. API công khai không đổi.

## Đã làm

Windows dùng lại đúng luật của web và di động (`TouchPointer`, `platform/touch.rs`), không có luật thứ hai: ngón đầu tiên là con trỏ và
nút chính, ngón khác bị bỏ qua, huỷ thì `PointerLeft` trước rồi mới nhả.

Riêng Windows cần thêm, vì winit 0.30.13 bỏ `WM_POINTERCAPTURECHANGED` và không bao giờ phát `TouchPhase::Cancelled`. Ngón bị hệ
thống lấy mất mà engine không biết thì mọi lần chạm sau bị coi là "ngón thứ hai" và bị bỏ:

| Tình huống | Xử lý | Kiểm bằng |
|---|---|---|
| Mất focus khi đang chạm | huỷ lần chạm, rồi `FocusChanged(false)` | `losing_focus_cancels_a_touch_the_system_may_take_silently` |
| Nhận focus sau khi chạm (chạm vào cửa sổ nền) | giữ lần chạm | `gaining_focus_keeps_the_touch` |
| Ứng dụng mở menu hệ thống khi đang chạm | huỷ lần chạm ngay cuối lượt xin menu, trước khi menu mở | `a_menu_about_to_open_cancels_the_touch_once` |
| Alt+Space khi đang chạm | huỷ lần chạm trước phím Space: winit báo phím (`WM_SYSCHAR`) rồi Windows mới mở menu | `alt_space_cancels_a_touch_the_system_may_take_silently` |
| Chuột rời cửa sổ (hoặc vào dải đổi cỡ của khung tự vẽ) khi đang chạm | bỏ `PointerLeft` của chuột, trạng thái khung vẫn cập nhật; lần chạm tự kết thúc bằng `PointerLeft` của nó | `the_mouse_leaving_does_not_cancel_a_touch`, `a_cancelled_touch_still_leaves_after_the_mouse_left` |
| Cửa sổ đóng khi đang chạm | không cần mã mới: ứng dụng thoát thì `dispatch_event` không phát gì thêm; ứng dụng giữ cửa sổ lại thì lần chạm đi tiếp | đọc mã |
| Chạm, rồi bấm chuột mà không di chuột | vị trí chuột không bị lần chạm ghi đè (winit không báo lại vị trí không đổi) | đọc mã |

Câu hỏi đã trả lời bằng cách đọc mã winit 0.30.13 (`platform_impl/windows/event_loop.rs`, `window.rs`), chưa thử trên máy thật:

| Câu hỏi | Trả lời |
|---|---|
| Có chuột giả đi kèm, thành bấm hai lần không? | Không thấy đường nào. winit trả 0 cho `WM_POINTERDOWN`, `WM_POINTERUPDATE`, `WM_POINTERUP` và không gọi `DefWindowProc`, nơi Windows đổi chạm thành chuột. Bước 1 kiểm lại |
| Giữ lâu có mở menu ngữ cảnh không? | Không: cùng lý do, không có `WM_RBUTTONDOWN` hay `WM_CONTEXTMENU`. Ứng dụng thấy `Primary` đang giữ. Bước 14 kiểm lại |
| Bút lơ lửng? | winit báo `Moved` không có `Started`; engine bỏ qua, kể cả khi bật chụm (`a_hovering_pen_reports_nothing_before_and_after_its_stroke`, `a_hovering_pen_does_not_start_a_pinch`) |
| Tỷ lệ màn hình? | Toạ độ winit là pixel vật lý trong vùng nội dung; engine chia cho tỷ lệ hiện tại ở mỗi sự kiện (`a_touch_is_reported_in_dp_at_the_current_display_scale`) |
| Nhiều cửa sổ? | Engine chỉ mở một cửa sổ, nên không có trạng thái ngón nào phải chia theo cửa sổ |
| Thanh tiêu đề và mép của hệ thống? | winit không xử lý `WM_NCPOINTER*`, nên Windows tự lo. Khung tự vẽ: xem "Còn hở" |

Chỗ nối trong `Runner` (`platform/mod.rs`) không có test tự động: nó cần vòng lặp winit thật.

## Còn hở

- Windows huỷ lần chạm (`POINTER_FLAG_CANCELED`, vd. lòng bàn tay) mà kèm cờ nhấc: winit báo `Ended`, nên engine coi là một lần bấm.
- Windows lấy ngón mà cửa sổ không mất focus và không qua hai đường mở menu ở trên (vd. cử chỉ ba ngón bỏ dở): engine không biết.
  Nếu lần nhấc không tới, nút chính coi như còn giữ và mọi lần chạm sau bị bỏ qua cho tới lần mất focus kế tiếp.
- Chuột rê giữa lần chạm vẫn tới ứng dụng: `PointerMoved` ở chỗ con chuột xen vào lần kéo bằng ngón. Không chặn chuột trong lúc chạm:
  khi ngón bị kẹt như mục trên thì chuột cũng chết theo; chặn cả lần nhả của nút chuột đã nhấn từ trước thì nút đó kẹt. Trên web cũng
  vậy (chuột và chạm là hai nguồn riêng). Chỉ `PointerLeft` của chuột bị bỏ; ngón bị kẹt thì hover của chuột có thể còn lại tới lần mất
  focus kế tiếp.
- `WM_MOUSELEAVE` giữa lần chạm: mã winit 0.30.13 không chặn. Nó phát `CursorLeft` cho mọi `WM_MOUSELEAVE`, và cả khi `WM_MOUSEMOVE` báo
  chuột đã ra ngoài, không xét ngón chạm. Con chuột thật rời cửa sổ khi ngón còn chạm là đủ. Riêng cú chạm có tự làm Windows gửi
  `WM_MOUSELEAVE` hay không thì chưa biết: chưa thử trên màn cảm ứng thật.
- Khung tự vẽ: chạm không kéo hay đổi cỡ cửa sổ. winit bắt đầu kéo bằng vị trí con trỏ chuột (`GetCursorPos`), mà chuột không ở chỗ
  ngón tay; hành vi thật chưa biết, nên lệnh `Drag` bị bỏ qua thay vì đoán.
- Chuột và ngón cùng nhấn một lúc: ứng dụng nhận hai lần nhấn `Primary`.
- Bật chụm: bút và một ngón (hay lòng bàn tay) cùng chạm thành cú chụm, và nét bút đang vẽ bị huỷ. winit không cho biết đâu là bút.
  Ứng dụng vẽ bằng bút nên để chụm tắt.

## Cách kiểm tay (chưa làm)

Cần Windows 11 có màn cảm ứng; bút nếu có. Chạy `cargo run -p macon-engine --example custom_frame -- --system` (in sự kiện con trỏ ra
console, trừ `PointerMoved`).

1. Chạm rồi nhấc trong nội dung: đúng một `Primary Pressed`, một `Primary Released`, rồi `PointerLeft`; toạ độ đúng chỗ chạm, ở
   tỷ lệ màn hình 100 % và 150 %. Không được có cặp nhấn/nhả thứ hai (Windows đổi chạm thành chuột), và không có `PointerLeft` nào
   giữa lúc nhấn và lúc nhả.
2. Kéo thanh cuộn ở mép phải bằng ngón: thanh đi theo ngón.
3. Giữ một ngón, chạm ngón thứ hai, nhấc ngón đầu, nhấc ngón thứ hai: chỉ ngón đầu có sự kiện. Chạm lại: có sự kiện.
4. Cửa sổ khác đang có focus, chạm vào nội dung: cửa sổ được focus và lần chạm vẫn đủ nhấn, nhả.
5. Giữ ngón, bấm Alt+Tab: `PointerLeft`, `Primary Released`, rồi `FocusChanged(false)`. Nhấc ngón, quay lại, chạm: có sự kiện.
6. Bấm `M` (hẹn giờ mở menu), rồi giữ ngón tới khi menu mở: `PointerLeft`, `Primary Released` trước khi menu hiện. Đóng menu, chạm lại: có
   sự kiện. Lặp lại với Alt+Space thay cho `M`: cùng thứ tự, trước phím Space.
7. Bấm `E` (hẹn giờ thoát), rồi giữ ngón: chương trình thoát, không treo, không có dòng sự kiện nào sau lúc thoát.
8. Đặt con trỏ chuột ở A, chạm ở B, rồi bấm chuột mà không di: toạ độ in ra là A.
9. Chạy lại không có `--system`: ba nút trên thanh bấm được bằng ngón; kéo thanh tiêu đề và mép bằng ngón không làm gì, không treo.
10. Để chuột trong cửa sổ, giữ một ngón trong nội dung, rồi đưa chuột ra ngoài: không có `PointerLeft` cho tới khi nhấc ngón; nhấc thì có
    `Primary Released` rồi `PointerLeft`. Đưa chuột vào rồi ra khi không chạm: có `PointerLeft`.
11. Bút: lơ lửng không in gì; chạm và nhấc như bước 1; ghi lại điều xảy ra khi giữ nút bên thân bút.
12. Chụm: chạy `cargo run -p macon-engine --example map_quads`. Một ngón kéo thì bản đồ đi theo; đặt ngón thứ hai rồi tách hai ngón thì
    bản đồ phóng quanh điểm giữa, không nhảy; nhấc một ngón thì bản đồ đứng yên; nhấc nốt, kéo lại bằng một ngón: bản đồ đi theo.
13. Vẫn `map_quads`, đang chụm thì bấm Alt+Tab, nhấc cả hai ngón, quay lại, kéo một ngón: bản đồ đi theo, không phóng.
14. Lại `custom_frame -- --system`: giữ một ngón yên 3 giây trong nội dung rồi nhấc. Chỉ có `Primary Pressed`, `Primary Released`,
    `PointerLeft`; không có `Secondary`, không có menu. Ghi lại nếu Windows vẽ vòng tròn "giữ lâu". Làm lại bằng bút.

Ghi lại: máy, bản Windows, tỷ lệ màn hình, log console.

## Lực nhấn của bút: phân tích, chưa làm

- winit có sẵn `Touch::force`: `Normalized` (áp lực chia 1024) khi áp lực từ 1 tới 1024, còn lại là `None`. Không có độ nghiêng, đầu tẩy hay
  nút thân bút.
- Ngón tay trên Windows cũng đi qua cùng phép đổi, nên có `force` không có nghĩa là bút.
- Một thông điệp có thể mang nhiều điểm cũ, nhưng winit đọc áp lực bằng `GetPointerPenInfo`, tức là giá trị hiện tại, cho mọi điểm. Nét
  vẽ nhanh sẽ có áp lực theo bậc dù vị trí đủ mịn.
- Thêm trường vào `PointerMoved` hay `PointerButton` làm hỏng mã đang dùng (hai biến thể này không `#[non_exhaustive]`). Cách không hỏng
  gì là sự kiện riêng ở mục 2 dưới đây.
- Khuyến nghị: chưa làm cho tới khi có ứng dụng cần vẽ bằng bút và có máy để thử.

## Đề xuất, chưa duyệt

1. **Cuộn bằng ngón.** Cần ngưỡng phân biệt bấm và vuốt, và quán tính. Khuyến nghị: làm ở `macon-ui`, nơi biết vùng nào cuộn được,
   sau khi có mục 2.
2. **Sự kiện chạm riêng** (`PlatformEvent` mới: mã ngón, pha, vị trí, lực, loại thiết bị). Mở đường cho đa chạm và lực bút. Đổi API
   công khai nên cần chủ dự án duyệt. winit 0.30 không cho biết là ngón hay bút.
3. **Kéo và đổi cỡ khung tự vẽ bằng ngón.** Khuyến nghị: thử `drag_window` trên máy có màn cảm ứng trước, rồi mới quyết.
4. **Báo huỷ đúng trên Windows.** Khuyến nghị: gửi bản vá cho winit (`WM_POINTERCAPTURECHANGED`, `POINTER_FLAG_CANCELED` thành
   `Cancelled`); có rồi thì bỏ được phần riêng Windows ở trên.
