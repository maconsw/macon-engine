# ISSUE-459, E7: chụm hai ngón

Trước việc này chỉ ngón đầu tiên có tác dụng, đóng vai chuột; bản đồ trên điện thoại không phóng được.

## 1. Thiết kế

Chọn (b): engine tính sẵn cử chỉ và phát `PlatformEvent::Pinch { phase, center, scale }`. **Experimental.** Ứng dụng tự bật bằng
`WindowConfig::with_pinch(true)`; mặc định tắt.

| Trường | Nghĩa |
|---|---|
| `phase` | `PinchPhase::Started`, `Moved`, `Ended`. Huỷ cũng là `Ended` |
| `center` | Điểm giữa hai ngón (dp). Đổi khi hai ngón cùng dịch, nên kéo hai ngón không cần trường riêng |
| `scale` | Khoảng cách hai ngón chia cho khoảng cách lúc `Started` |

Ứng dụng nhớ tỷ lệ và điểm bản đồ dưới `center` lúc `Started`; mỗi `Moved` thì đặt tỷ lệ bằng `tỷ lệ đó * scale` và đưa điểm đó về
dưới `center`.

**Vì sao không chọn (a), chạm thô có id.** Mỗi ứng dụng phải tự theo dõi ngón, tự chọn cặp, tự bỏ lần nhấn chuột giả và tự xử lý ngón
thứ ba, huỷ, mất focus, đổi tỷ lệ màn hình. (b) làm các việc đó một lần, có test. (a) vẫn thêm được sau.

**Vì sao phải bật.** Khi ngón thứ hai chạm, lần nhấn chuột giả phải bị huỷ, nếu không nhấc tay ra là thành một lần bấm. Trước đây
ngón thứ hai bị bỏ qua, nên huỷ cho mọi ứng dụng sẽ làm đứt cú kéo của ứng dụng cũ mỗi khi lỡ chạm thêm ngón. `Ctrl` + cuộn cũng vậy:
đổi `Scroll` thành `Pinch` cho mọi ứng dụng thì ứng dụng cũ mất cú cuộn đó.

**Vì sao `scale` tính từ đầu cử chỉ, không tính từng bước.** Trình duyệt và Android báo từng ngón một. Hai ngón cùng dịch dọc theo
đường nối chúng thì ngón thứ nhất làm khoảng cách tăng, ngón thứ hai trả nó về. Nếu bản đồ đang ở mức phóng lớn nhất, bước tăng bị chặn
còn bước giảm thì không, nên chỉ kéo thôi mà bản đồ nhỏ dần.

Biến thể `Pinch` là `#[non_exhaustive]`, dựng bằng `PlatformEvent::pinch(..)`: thêm trường sau này (vd. góc xoay) không làm hỏng mã dùng.

## 2. Luật (khi đã bật)

| Tình huống | Ứng dụng nhận |
|---|---|
| Ngón đầu chạm, kéo, nhấc | Như cũ: con trỏ và nút chính |
| Ngón thứ hai chạm | `PointerLeft`, nhả `Primary` (kiểu huỷ, không thành bấm), `Pinch Started` với `scale` 1 |
| Một trong hai ngón di chuyển | `Pinch Moved` nếu tâm hay hệ số đổi |
| Nhấc hoặc huỷ một ngón của cặp | `Pinch Ended`; chỗ nhấc bị bỏ qua nên không nhảy |
| Ngón còn lại sau đó | Không gì cả, tới khi có ngón khác chạm (lại thành cặp) hoặc nó nhấc lên |
| Ngón thứ ba trở đi | Không gì cả. Một ngón của cặp nhấc thì hai ngón chạm sớm nhất còn lại thành cặp mới: `Ended`, `Started` |
| Mất focus, Alt+Space, mở menu hệ thống (Windows); ứng dụng bị treo (di động) | `Pinch Ended` trước, quên mọi ngón |
| Trang web dừng ứng dụng giữa lúc chụm (`stop_on_canvas`) | `CloseRequested` là sự kiện cuối, không có `Pinch Ended` |
| Tỷ lệ màn hình đổi giữa chừng | Lần di chuyển kế tiếp là `Ended`, `Started` theo tỷ lệ mới |
| Hai ngón báo trùng một chỗ | Khoảng cách được coi là ít nhất 1 pixel, `scale` luôn hữu hạn |
| Trình duyệt: chụm touchpad, hoặc `Ctrl` + con lăn | `Started`, `Moved`, `Ended` liền nhau ở chỗ con trỏ, thay cho `Scroll`. Trong lúc hai ngón đang chụm thì lần cuộn đó bị bỏ, để hai cú chụm không lồng nhau |

Mã: `platform/pinch.rs` (cặp ngón, hàm thuần), `platform/touch.rs` (nối với con trỏ), `platform/page.rs` (con lăn trên web).

## 3. Giới hạn

- Không có góc xoay, quán tính, và không kéo tiếp được bằng ngón còn lại.
- Chụm touchpad chỉ có trên web. Chrome, Edge và Firefox báo cú chụm là con lăn kèm `ctrlKey`, không phân biệt được với `Ctrl` + con lăn
  thật; Safari chưa kiểm. Mỗi sự kiện phóng nhiều nhất 1,28 lần. Trên native, winit 0.30.13 chỉ phát `PinchGesture` ở macOS (và iOS nếu
  bật); engine chưa nối, nên trên macOS cú chụm bị bỏ qua. Windows và Linux: chưa kiểm hệ thống gửi gì khi chụm touchpad.
- Trang tự khai `touch-action` khác `none` trong `style` của canvas thì trình duyệt có thể lấy mất cử chỉ.
- Linux và macOS chưa hỗ trợ màn cảm ứng (như cũ).
- Windows lấy mất một ngón mà không báo và cửa sổ không mất focus: engine tưởng ngón đó còn chạm, lần chạm sau thành chụm. Cùng loại giới
  hạn đã ghi ở `ISSUE-242.md`.
- **Chưa thử trên màn cảm ứng hay touchpad thật.** Mới kiểm bằng test và đọc mã winit 0.30.13. Bước kiểm tay: `web_map/README.md`, dòng 15,
  15b và C1 tới C8. `map_quads` dùng cùng sự kiện.
