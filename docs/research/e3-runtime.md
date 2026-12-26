# E3 Runtime: nhật ký các bước

Thiết kế: `E3_RUNTIME.md` và ADR 0011 (nằm ở repo macon-ui, trạng thái Proposed/Draft v1). Mỗi bước một PR nhỏ.

## E3.0: `#[non_exhaustive]` cho `PlatformEvent`

Thay đổi phá vỡ MỘT lần (API chưa freeze): ngoài crate, `match` trên `PlatformEvent` phải có nhánh `_`. Từ đây thêm biến thể
(`Woken`, `Timer` ở E3.1) không còn là thay đổi phá vỡ.

- ĐỎ (trước thuộc tính): doctest `compile_fail` của `PlatformEvent` (liệt kê mọi biến thể, không `_`) → `FAILED` vì mã biên dịch được.
- XANH (sau): doctest đó biên dịch lỗi đúng như mong đợi; doctest "cách viết đúng" (có `_`) chạy xanh; mọi example trong crate vẫn build (đều đã có `_`).
- Với `MACON_REQUIRE_GPU=1`: toàn bộ workspace xanh (73 lib + các test tích hợp + 2 doctest).
- macon-ui: không dùng `PlatformEvent` (grep rỗng). NHƯNG phát hiện lệch có sẵn, không do E3.0: `macon-ui/tests/engine_contract.rs`
  import `macon_engine::geometry::dp_to_physical`, hàm có ở rev ghim `30d26e0` nhưng KHÔNG còn trên `main` của engine → khi macon-ui
  nâng rev lên main sẽ không biên dịch được (đã thử bằng `--config patch` trỏ tới nhánh này; lỗi duy nhất là E0432 này).

## E3.1: Proxy wake + hẹn redraw (đường cửa sổ)

Thêm: `time` (`Clock`, `SystemClock`, `ManualClock`), `scheduler` (`Scheduler`, `TimerId`, `Proxy`),
`Context::{proxy, request_redraw_after/at, set_timer_after/at, cancel_timer}`,
`PlatformEvent::{Woken, Timer}`, và `user_event`/`new_events`/`about_to_wait` ở vòng lặp winit.
Không thêm dependency.

Khác bản nháp spec (để PM/người duyệt biết):
- `Scheduler::after(now, delay)` nhận `now` tường minh (scheduler thuần, không giữ đồng hồ).
- `Context::request_redraw_after/at`, `set_timer_after/at` trả `Result<TimerId, Error>` (không nuốt
  lỗi tràn `Instant` / quá 65 536 hẹn: `Error::Budget`). `cancel_timer` có hiệu lực ngay.
- `Proxy::wake` và `Proxy::request_redraw` dùng chung một cờ nguyên tử: chỉ gửi một sự kiện winit khi
  cờ chuyển từ 0 sang khác 0, nên N lần `wake` trước khi vòng lặp xử lý chỉ ra một `Woken`.
- `EventLoopProxy<()>` được bọc `Mutex` trong `Waker` nội bộ để `Send + Sync` không phụ thuộc nền tảng
  (trên Windows 0.30.13 nó đã `Send + Sync`, kiểm bằng biên dịch; Linux/macOS không kiểm riêng).

Kiểm thử (đỏ → xanh): mutation `due_events` bỏ qua hẹn redraw làm `redraw_timer_gives_exactly_one_frame_at_its_deadline`
và `many_redraw_timers_due_together_give_one_frame` FAIL; khôi phục thì PASS. Các test scheduler/proxy
viết cùng lúc với cài đặt (không có phiên bản "code cũ" để chạy đỏ vì API chưa tồn tại).

Sửa sau (2026-12-26): `due_events` gỡ mọi hẹn đến hạn rồi mới phát, nên ở cửa sổ `cancel_timer` không chặn được hẹn cùng loạt
(headless thì chặn được). Nay là `fire_due`: từng hẹn chỉ rời bảng khi tới lượt bắn. Test
`cancelling_a_timer_due_in_the_same_turn_stops_it` đỏ trước khi sửa.

Số đo cửa sổ thật (`cargo run --release --example timer_probe`, Windows 11, máy dev, 3 lần chạy,
chỉ để ghi nhận, không có ngưỡng):

| Chỉ số | Kết quả |
|---|---|
| Hẹn redraw 50 ms, độ trễ thêm (n=40) | p50 308–369 µs, p95 578–673 µs, max 59–80 ms |
| `Proxy::wake` từ luồng nền → `Woken` (n=40) | p50 814–912 µs, p95 1,06–1,20 ms, max 1,25–2,52 ms |
| Rảnh `OnDemand` 2 s | 0 khung (3/3 lần) |

Độ phân giải bộ hẹn Windows: độ trễ p50 dưới 1 ms cho thấy `WaitUntil` không bị làm tròn theo nhịp
~15,6 ms trên máy này. Chưa tìm nguyên nhân (không đọc cách winit đặt timer). Outlier max 59–80 ms
chưa được điều tra (nghi vòng đầu gồm khởi tạo/ vẽ lần đầu, **chưa xác minh**). Hạn 50 ms trong
spec chỉ đo, không chặn CI.

Chưa kiểm: kiểm tay trên cửa sổ thật ngoài probe này (BLOCKED theo quyết định người dùng, không chặn
E3); Linux/macOS (CI chỉ chạy test mô phỏng, không mở cửa sổ).

## E3.2: headless dùng chung scheduler/App

`headless::run(HeadlessConfig, app, on_frame)`: cùng trait `App`, cùng `Context`, cùng `LoopState`,
`settle`, `due_events`, `Timers` và `Proxy` với đường cửa sổ (các mục này chuyển thành `pub(crate)` trong
`platform`). Chờ bằng `Condvar` (không busy-loop); `TimeMode::Virtual` dùng `ManualClock` và nhảy
tới hẹn kế tiếp không ngủ. Renderer offscreen tạo lười ở khung đầu tiên có `draw/clear` (app không
vẽ thì không cần adapter GPU). Không giữ khoá GPU lúc chờ.

Quyết định nhỏ (không có trong spec, cần người duyệt biết):
- `RedrawMode::Continuous` ở headless được nhịp danh nghĩa 16,667 ms (60 Hz) giữa hai khung, theo đồng
  hồ đã chọn; nếu không, thời gian ảo không bao giờ tiến và vòng lặp không dừng.
- Ảo + không còn hẹn + không `duration`: chặn chờ `Proxy::wake` (không thoát im lặng); cần `exit`.
- `duration` tràn `Instant` → `Error::Budget`.

Kiểm thử: 8 test lib (cùng chuỗi sự kiện với mô phỏng cửa sổ, 10 s ảo chạy mili-giây, rảnh thật không
quay vòng, wake từ luồng nền ở cả hai chế độ, Continuous, tràn) + 3 test tích hợp GPU (animation
16 ms × 1 s ảo: 62 khung, từng ảnh bằng ảnh dựng trực tiếp; hai headless song song; headless đang chờ
không giữ khoá GPU). RED bằng mutation: bỏ `redraw_pending |= redraw` làm
`redraw_timer_gives_exactly_one_frame_at_its_deadline_in_headless` FAIL. Test "không giữ khoá GPU" chưa có
phiên bản đỏ (chưa thử cố ý giữ khoá); nó treo/abort bằng watchdog nếu vi phạm.
