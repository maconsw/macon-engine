# Macon Engine `0.1.0-alpha.1`: Developer Preview

> **Đã phát hành dưới dạng pre-release.** Tag `v0.1.0-alpha.1` trỏ tới commit `218c7fc`; GitHub pre-release tạo ngày 2026-12-12. Các mục "Đã có", "Giới hạn đã biết" và "Chưa có" bên dưới mô tả bản alpha.1 tại tag đó. Mọi thay đổi trên `main` sau tag nằm riêng ở mục "Chưa phát hành" ngay dưới đây, KHÔNG sửa vào nội dung của alpha.1.

## Chưa phát hành (sau `v0.1.0-alpha.1`)

**Thay đổi phá vỡ API**
- `OffscreenConfig`, `HeadlessConfig`, `WindowConfig`, `ResourceBudget`, `ResourceStats` và `Diagnostics` là `#[non_exhaustive]`: ngoài crate không dựng được bằng struct literal, kể cả `Struct { a, ..Default::default() }` (lỗi `E0639`). Dựng bằng `new`/`with_*`/`default()` rồi gán trường công khai nếu cần; khi tách trường bằng pattern thì thêm `..`. Hướng dẫn chuyển đổi: `docs/SDK.md`, mục 1.
- `NamedKey`, `Key` và `CursorIcon` (module `input`) là `#[non_exhaustive]`: ngoài crate, `match` đầy đủ mà không có nhánh `_` thành lỗi `E0004`. Chuyển đổi: thêm nhánh `_ => {}`; dựng giá trị và so sánh không đổi. Bản cũ (tag `v0.1.0-alpha.1`, rev `1f6d193`) vẫn dùng được, không phải di chuyển nếu giữ ghim. Hướng dẫn: `docs/SDK.md`, mục 1.
- `PlatformEvent::Key` có thêm trường `physical: PhysicalKey` (E-KEY-PHYS) và biến thể này là `#[non_exhaustive]`: ngoài crate, literal `PlatformEvent::Key { .. }` là lỗi `E0639`, pattern liệt kê trường mà thiếu `..` là lỗi biên dịch. Chuyển đổi: dựng bằng `PlatformEvent::key(..)` (chữ ký không đổi) hoặc `PlatformEvent::key_with_physical(..)`, thêm `..` vào pattern. Mã đã theo hướng dẫn trước (constructor, pattern có `..`) không phải sửa. Hướng dẫn: `docs/SDK.md`, mục 1.

**Thay đổi hành vi (không đổi chữ ký)**
- `TextSystem::load_font` không còn gán font nạp đầu tiên làm `SansSerif`/`Serif`/`Monospace` khi hệ thống có font hệ thống (tạo bằng `TextSystem::new()`, và là hệ thống mà `platform::run`/`headless::run` dùng): app nạp một icon font đầu tiên không còn biến toàn bộ chữ sans-serif thành icon. Hệ thống không có font hệ thống (`TextSystem::deterministic()`, `with_font_data`) giữ nguyên hành vi cũ (font đầu tiên thành cả ba họ generic). Cách giữ hành vi cũ ở `TextSystem::new()`: ngay sau `load_font`, gọi lần lượt `set_generic(FontFamily::SansSerif, id)`, `set_generic(FontFamily::Serif, id)` và `set_generic(FontFamily::Monospace, id)` (đã chạy được ở bản cũ).
- Windows: `TextSystem::new()` đặt sẵn họ generic theo font có thật: `SansSerif` = Segoe UI, `Serif` = Times New Roman, `Monospace` = Cascadia Mono (không có thì Consolas); họ nào không có font thì giữ mặc định của cosmic-text. Trước đây `Monospace` rơi về Segoe UI (tỉ lệ) nên chữ "đơn cách" không đều bề rộng; nay đơn cách thật, nên app cửa sổ dùng `Monospace`/`Serif` trên Windows đổi hình ảnh (chưa có golden cửa sổ để so). Linux/macOS không đổi; golden dùng `deterministic()` nên không ảnh hưởng. Cách giữ hành vi cũ: `set_generic(FontFamily::Monospace, id)` với `id` của `system_font("Segoe UI")` (tương tự cho Serif/SansSerif).
- Đường cửa sổ phát `PlatformEvent::MemoryPressure(Hidden)` khi cửa sổ bị che hoặc thu nhỏ (kích thước 0) liên tục 30 giây ("ẩn lâu"; che thoáng qua ngắn hơn không phát gì) và `MemoryPressure(Normal)` khi hiện lại (chỉ khi mức đổi). Khi `Hidden`, hạn mức cache hạ về hàng LowMemory và loại `GpuLayer` về 0: pool texture viewport bỏ hết texture giữ qua khung, khung đầu khi hiện lại tạo lại texture. App `match` có nhánh `_` (bắt buộc vì `#[non_exhaustive]`) thì không phải đổi gì. Headless chỉ có sự kiện này khi kịch bản đưa vào (`InputScript` nhận `MemoryPressure`).
- Pool texture viewport chỉ giữ texture qua khung khi đặt trước được trong loại `GpuLayer` của sổ cái (Balanced 64 MiB, LowMemory 16 MiB, Performance 128 MiB; `OffscreenRenderer` dùng độc lập có sổ riêng hồ sơ Balanced). Cảnh có tổng texture viewport giữ qua khung lớn hơn hạn mức này thì phần vượt được tạo lại mỗi khung (trước đây được giữ tới trần cứng `ResourceBudget`). Cách giữ hành vi cũ gần nhất: `Context::set_memory_profile(MemoryProfile::Performance)`.
- Bộ nhớ đệm bố cục chữ: trần 32 MiB (và 4 MiB của vùng thử) nay tính bằng byte THẬT đếm theo cấu trúc (gồm glyph đã dàn và điểm dừng caret, sai số so với RSS −13%..+9% trên bộ chuỗi đo), thay cho ước lượng theo độ dài chuỗi của #87 vốn thấp hơn thật tới khoảng 2 lần. Cùng con số nên cache chứa ít mục hơn trước khoảng bằng tỉ lệ đó (cỡ 400 hàng terminal 200 byte đã vẽ; tải `term_grid_bench` không đổi số lần shape). Gắn sổ cái (cửa sổ, headless) thì mục mới được đặt trước, bị từ chối thì đuổi LRU rồi hỏi lại, vẫn bị từ chối thì không lưu (chữ vẫn đúng).

**Thêm mới (không phá vỡ)**
- Sổ cái bộ nhớ cache (R0-MEM, ADR 0017 QĐ-12): module `memory` (`MemoryLedger`, `CacheDesc`, `CacheHandle`, `CacheKind`, `CacheError`, `Reservation`, `MemoryProfile`, `MemoryPressure`, `MemoryStats`/`CacheStats`/`KindStats`, `limit_for`); trên `Context`: `register_cache`, `unregister_cache`, `set_cache_weight`, `try_reserve`, `release`, `report_cache`, `cache_quota`, `memory_profile`, `set_memory_profile` (lệnh hoãn), `memory_pressure`, `memory_stats`; `PlatformEvent::MemoryPressure(MemoryPressure)` (enum đã `#[non_exhaustive]`). Hồ sơ mặc định `Balanced`. Chi tiết: `docs/SDK.md` mục 7.1; số đo: `docs/research/r0-mem.md`.
- Font qua `Context`: `load_font`, `font_by_name`, `system_font`, `is_monospace`, `set_generic`, `set_font_config` (ủy quyền cho `TextSystem` của chính vòng lặp, có hiệu lực ngay). `FontId` cấp qua `Context` dùng được trong mọi `TextStyle`/`DisplayList` của lần chạy đó.
- `TextSystem::system_font(family_name)`: tìm font hệ điều hành theo tên họ (vd. `"Cascadia Mono"`, `"Consolas"`), không tốn ngân sách byte font, không bao giờ đổi họ generic. `TextSystem::is_monospace(id)`: face có tự khai báo đơn cách không.
- Constructor và setter `with_*` cho các struct cấu hình: `OffscreenConfig::new`, `HeadlessConfig::with_*`, `WindowConfig::new`/`with_title`/`with_size`, `ResourceBudget::new`/`with_*`.
- Phím mở rộng: `NamedKey::{Insert, ContextMenu, Pause, PrintScreen, ScrollLock, CapsLock, NumLock, F13..F24}`. CapsLock trước đây ra `Key::Unidentified`, nay ra `Key::Named(NamedKey::CapsLock)` (đổi hành vi nhỏ).
- `PlatformEvent::key(key, state, repeat, modifiers)`: dựng sự kiện phím từ ngoài crate, thay cho literal biến thể.
- Phím vật lý (E-KEY-PHYS): `input::PhysicalKey` (`Copy + Eq + Hash`, `#[non_exhaustive]`) là vị trí phím theo bàn phím US (chuẩn `KeyboardEvent.code` của W3C), không đổi theo Shift, bố cục hay IME: chữ, số, dấu câu (cả phím ISO/Nhật), `Space`/`Enter`/`Tab`/`Backspace`/`Escape`/`CapsLock`/`ContextMenu`, phím bổ trợ trái/phải, điều hướng, `PrintScreen`/`ScrollLock`/`Pause`, bàn số và `F1`..`F24`; phím có tên ở nền tảng mà engine chưa đặt tên (media, `F25`+, ...) là `Unnamed(thứ tự)` (thứ tự do engine cấp, khác `0`); phím nền tảng không đặt tên là `Unidentified(mã quét gốc)`, giữ nguyên mã (hai biến thể không bao giờ trùng nhau; `0` là mã dành cho "thiếu mã hoặc mã 0 của nguồn", nên `Unidentified(0)` gồm cả hệ điều hành không báo mã lẫn mã gốc đúng bằng `0`, vd. `Xkb(0)`); cả hai ổn định trong một lần chạy; `Unnamed` khác nhau giữa các phím, còn `Unidentified` chỉ phân biệt các phím có mã hữu dụng (khác `0`) trong cùng một nguồn. Có trong `PlatformEvent::Key::physical`, ánh xạ từ winit bằng một `match`, không cấp phát, không lộ kiểu winit. Ghép nhấn/nhả phím bằng `physical` thay cho phím logic: nhấn Shift+1 (`"!"`), thả Shift trước rồi nhả 1 (`"1"`) nay ghép được (trước đây ứng dụng ghép theo phím logic sẽ kẹt phím). `PlatformEvent::key_with_physical(key, physical, state, repeat, modifiers)` đặt phím vật lý tường minh; `PlatformEvent::key(..)` đoán theo bố cục US. Headless: `InputScript::type_text` sinh phím vật lý theo bố cục US (cùng giá trị ở nhấn và nhả), `InputScript::with_key(at, key, physical, state, modifiers)` đặt tường minh. Cần kiểm tay trên cửa sổ thật: `docs/SDK.md`, mục "Cần kiểm tay".
- `Context::set_title(title)`: đổi tiêu đề cửa sổ sau khi `event` trả về (lần gọi cuối thắng; chỉ gọi hệ điều hành khi đổi). Lọc ký tự điều khiển, ký tự định dạng hai chiều và cắt ở 1024 ký tự (chỉ duyệt 8192 ký tự đầu vào) vì tiêu đề có thể là dữ liệu không tin cậy; headless không làm gì. Cần kiểm tay: tiêu đề tiếng Việt trên cửa sổ thật (`runtime_window`, nhấn phím).
- Kịch bản input cho headless: `headless::InputScript` (danh sách sự kiện theo mốc thời gian, có `type_text`) và `headless::HeadlessRunner` (`new`, `with_script`, `run`); `headless::run` giữ nguyên. Thêm `Error::InvalidEvent` (`Error` đã `#[non_exhaustive]`): `InputScript::push`/`with` trả lỗi này khi sự kiện do engine sở hữu (`RedrawRequested`, `Woken`, `Timer`, `Frame`, `ClipboardText`) bị đưa vào kịch bản, hoặc khi `ImePreedit` có `cursor` sai hợp đồng (đầu > cuối, vượt độ dài `text`, giữa một ký tự UTF-8). Thứ tự phát của driver headless: mỗi bước phát đúng một việc đến hạn có (mốc, thứ tự tạo) nhỏ nhất trong sự kiện kịch bản, hẹn giờ, `Woken` và khung; hòa mốc thì kịch bản trước, rồi hẹn giờ và khung theo thứ tự tạo, nên hẹn tự đặt lại `0 ms` không bỏ đói khung; việc có mốc sau `duration` không được phát. Kịch bản có trần `headless::MAX_SCRIPT_EVENTS` = 1 000 000 sự kiện (bằng `DEFAULT_MAX_EVENTS`); `push`, `with` và `type_text` trả `Error::Budget` khi vượt, `type_text` tính trước số sự kiện nên chuỗi quá lớn bị từ chối trước khi cấp phát, và `type_text` trả `Result<InputScript, Error>`.
- `Context::set_ime_allowed(bool)` (E-TXT5, ADR 0016 QĐ-13): bật/tắt IME của cửa sổ; lệnh hoãn, lần gọi cuối thắng, chỉ báo hệ điều hành khi giá trị đổi. Mặc định giữ `true` như trước, nên không đổi hành vi nếu không gọi; headless hợp lệ và không làm gì. Hành vi tắt IME giữa lúc đang soạn trên Windows chưa kiểm tay (`docs/SDK.md`, mục "Cần kiểm tay").
- Clipboard văn bản (E-TXT4, ADR 0016 QĐ-8, QĐ-9): `Context::set_clipboard_text(text) -> Result<(), ClipboardError>` (lệnh hoãn, lần gọi cuối thắng, chỉ áp khi cửa sổ có focus, lỗi ghi của OS không báo) và `Context::request_clipboard_text()` (kết quả đến bằng biến thể mới `PlatformEvent::ClipboardText(Result<String, ClipboardError>)` ngay sau sự kiện đã xin). Đọc chỉ được phục vụ khi yêu cầu gửi trong lúc xử lý `Key`/`PointerButton` và cửa sổ có focus, ngược lại `Err(NotAllowed)`. Module mới `clipboard`: `ClipboardError` (`#[non_exhaustive]`) và `MAX_CLIPBOARD_TEXT_BYTES` = 16 MiB (cả ghi và đọc). Headless dùng clipboard trong bộ nhớ (bắt đầu rỗng, đọc ra `NotText`), không chạm clipboard hệ thống; `ClipboardText` là sự kiện do engine sở hữu, `InputScript` từ chối. Ví dụ `clipboard_probe` (cửa sổ) để kiểm tay; kết quả Windows: cần kiểm tay (`docs/research/clipboard-windows.md`).
- Phụ thuộc mới: `arboard` 3.7 (`MIT OR Apache-2.0`, `default-features = false`, không bật `wayland-data-control`). Trên Windows kéo `clipboard-win` 5.5 và `error-code` 3.4 (`BSL-1.0`): `deny.toml` thêm ngoại lệ giấy phép THEO TÊN cho đúng hai crate này (không thêm `BSL-1.0` vào `allow` chung), theo quyết định của chủ dự án (ADR 0016 mục 9.1). Không kéo `image`.
- Profiler khung (R0-PROFILE, ADR 0017 QĐ-14, QĐ-14.1, QĐ-15), module mới `profile`: `FrameStats` (số đo của một lần thử khung: id, `outcome`, bộ đếm encode/upload/present, thời gian CPU từng pha, mẫu GPU), `FrameAttemptOutcome`, `GpuSample`, `ProfileLevel` (`Off`, `Counters` mặc định, `Timings`, `GpuTimings`), `FrameReport` và `Percentiles` (bảng p50/p95/p99). Đọc bằng `Context::frame_stats()`, `Context::frame_attempt_id()` (chỉ `Some` trong `RedrawRequested`) và `OffscreenRenderer::last_frame_stats()`; đặt mức bằng `Context::set_profile_level` (lệnh hoãn), `OffscreenConfig::with_profile_level` (trường mới `profile_level`) hoặc `OffscreenRenderer::set_profile_level`. `frame_attempt_id` tăng mỗi lần thử kể cả bị bỏ/lỗi/thử lại, `presented_frame_id` chỉ tăng khi present. Ở `GpuTimings`, cửa sổ đọc timestamp bằng vòng query không chặn (số về trễ, ghép theo `GpuSample::attempt_id`); đường cửa sổ không bao giờ chờ GPU. Ví dụ mới `frame_report`; `term_grid_bench` có thêm `--profile`. Số đo chi phí: `docs/research/r0-profile.md`.

**Thay đổi hành vi nhỏ**
- Đường cửa sổ xin feature `TIMESTAMP_QUERY` khi adapter có (như offscreen đã làm), để profiler đo được thời gian GPU (ADR 0017 Q4). Không đổi gì khi adapter không có feature này.

- `TextStyle::with_max_width(f32)` và `TextStyle::with_family(FontFamily)` (`const fn`, E-TXT3+ bước T3a, ADR 0016 QĐ-12): tên theo quy ước `with_*`, cùng hành vi với `wrapped`/`family`. Hai tên cũ GIỮ NGUYÊN, chưa `#[deprecated]` (sẽ deprecate ở PR phá API T3c, sau khi macon-ui và macon-studio đã chuyển). Mã mới nên dùng `with_*`. Thêm kiểu `text::FontWeight` (1..=1000, hằng `THIN`…`BLACK`) và `text::FontStyle` (`Normal`/`Italic`/`Oblique`, `#[non_exhaustive]`): CHƯA nối vào `TextStyle` và dàn chữ chưa dùng, nên chưa đổi kết quả vẽ; bước nối (kèm `#[non_exhaustive]` cho `TextStyle`/`Span`, là thay đổi phá API) là PR-T3c.
**Hiệu năng**
- Bộ nhớ đệm bố cục chữ nay là bảng băm LRU (2048 mục, 32 MiB ước lượng, tính chung cả vùng thử) thay cho danh sách 64 mục, kèm vùng thử 64 mục / 4 MiB và bộ lọc bit "đã thấy" cố định 16 KiB: khi cache đã đầy, chuỗi thấy lần đầu chỉ vào vùng thử, nên chữ đổi mỗi khung (`churn`) chủ yếu xoay vòng ở vùng thử và không chậm hơn cache cũ (đo ở `docs/research/term-grid-bench.md`); vùng chính không được bảo đảm nguyên vẹn: vùng thử lớn lên lấy chỗ của tối đa 64 mục cũ nhất của nó một lần, và mỗi chuỗi mà bộ lọc báo nhầm "đã thấy" (khoảng 1,4-2,7%) hoặc đã thấy mà bị đẩy khỏi vùng thử loại thêm một mục cũ nhất của vùng chính (chi tiết ở `docs/SDK.md` mục 7); cái giá là khi đã đầy, màn hình mới có hơn 64 chuỗi khác nhau shape thêm một lần ở lần vẽ thứ hai. vách đá dời từ 64 mục lên sức chứa thật = min(2048, 32 MiB / chi phí một mục), chi phí một mục = 6 KiB + 192 B x độ dài chuỗi (byte) + `size_of::<Span>()` x số span: với chuỗi không span, khoảng 750 mục cho chuỗi 200 byte (hàng terminal), khoảng 10 mục cho chuỗi gần 16 KiB (chuỗi dài hơn thì ít mục hơn; mỗi span trừ thêm; mỗi tổ hợp chuỗi/span/cỡ/họ font/`max_width`/scale là một mục riêng). Màn hình có hơn 64 chuỗi nhưng nằm trong sức chứa đó vẽ lại không shape lại (benchmark 64/65 hàng không còn vách đá); tập làm việc duyệt tuần tự theo vòng mà vượt sức chứa thì không có bảo đảm trúng và về lâu dài có thể shape lại gần như mọi lần, xem `docs/SDK.md` mục 7. Tra cứu không cấp phát, vẽ lại cùng bố cục không dàn lại glyph. Không đổi API công khai. Số đo: `docs/research/term-grid-bench.md`; ví dụ đo: `term_grid_bench`.

**Tài liệu**
- ADR 0014 (SharedGpu, quyền sở hữu GPU) và chỉ mục ADR: thiết kế, chưa có mã.

Đây là bản xem trước cho lập trình viên, **không phải bản đa dụng**. API chưa đóng băng và có thể đổi giữa các bản. Dự kiến chỉ phát hành mã nguồn (tag + GitHub pre-release; việc tag/release chưa được duyệt), **không** lên crates.io (`publish = false`). Mốc đa dụng cho desktop là `0.1.0-beta.1` với điều kiện riêng (mục "Chưa có" bên dưới).

Mọi khẳng định dưới đây có bằng chứng trong repo (test, tài liệu `docs/research/`, lịch sử git); chỗ nào chưa ai kiểm thì ghi "chưa kiểm".

## Đã có

### Cửa sổ và vòng lặp sự kiện
- Mở cửa sổ, khởi tạo GPU (wgpu), vòng lặp sự kiện (winit) theo kiểu của Macon: kiểu `winit` và `wgpu` không lộ ra API công khai.
- Trait `App` và `Context`; chế độ vẽ `RedrawMode::OnDemand` (chỉ vẽ khi có yêu cầu) và `Continuous` (vẽ liên tục theo vsync, tạm dừng khi cửa sổ bị che theo thiết kế; chưa đo ở máy thật).
- `Proxy` để đánh thức vòng lặp từ luồng khác; hẹn giờ và hẹn vẽ lại theo mốc thời gian (E3.1); đồng hồ giả (`ManualClock`) cho test.
- Input thô (chuột, cuộn, phím) theo kiểu của Macon, vị trí tính bằng dp; `Context::set_ime_cursor_area` (E6a.5, test IME giả lập).
- `PlatformEvent::Frame(FrameOutcome)` (`FrameOutcome`/`RetryReason` công khai) chỉ được phát khi khung KHÔNG phải `Success { presented: true }`: cần thử lại, bỏ phần vượt ngân sách, lỗi GPU, hoặc không present (cửa sổ bị che/kích thước 0); khung thành công bình thường không phát sự kiện; `Context::resource_stats` và `Context::set_budget` (E4.3); lỗi hết bộ nhớ/validation được gom bằng error scope quanh từng khung, mất device chỉ được báo ở đường cửa sổ (E4.4); `OffscreenRenderer` chưa có cơ chế báo mất device riêng (E4.4).
- `PlatformEvent` là `#[non_exhaustive]`: ngoài crate, `match` phải có nhánh `_`.

### Chạy không cửa sổ (headless)
- `headless::run` chạy cùng trait `App`, cùng `Context`, cùng hẹn giờ/`Proxy` như đường cửa sổ, dùng cho test animation, screenshot và CI không có màn hình. Có test đối chiếu hai đường nhận cùng một chuỗi sự kiện.
- Ba example theo mức độ: `runtime_window`, `runtime_headless`, `runtime_animation` (E3.3); `runtime_headless` chạy trong job `gpu-linux` của CI.

### Vẽ 2D
- `DisplayList` thuần dữ liệu, đơn vị dp: hình chữ nhật (bo góc, viền), đoạn chữ, viewport nhúng (nội dung là một `DisplayList`), và **nhóm clip hình chữ nhật** (E5.1; lồng nhau thì giao, áp cho hình, chữ và viewport; cạnh cứng theo pixel vật lý, không khử răng cưa).
- Quy đổi DPI 100/125/150/200%: test pixel offscreen ở 1,0, 1,25, 1,5 và 2,0.
- Ngân sách tài nguyên (`ResourceBudget`) và đếm phần bị bỏ (`Diagnostics`): vượt giới hạn thì phần vượt bị bỏ và được đếm, không im lặng.
- `OffscreenRenderer` + `Image::write_png`: vẽ ra ảnh RGBA không cần cửa sổ (screenshot, ảnh golden).

### Chữ
- Đo và dàn chữ bằng cosmic-text: span, kiểu chữ, font nhúng và font hệ thống, danh sách font dự phòng, ngân sách byte font.
- Caret, `hit_test`, vùng chọn theo grapheme; chỉ số chuỗi (byte/char/grapheme/UTF-16) trong `text_index`.
- BiDi tự động (Hebrew, Arabic), Devanagari, Thai, CJK (Hán giản thể, kana, dấu câu), dấu phụ và ký tự điều khiển BiDi: hành vi thật được ghim bằng test (`tests/text_bidi*.rs`, `text_scripts.rs`, `text_cjk.rs`), golden RTL ở 100/125/150/200%.
- Emoji màu: CBDT, sbix và COLR v0 (atlas RGBA8 tạo lười, 4 MiB, tính vào ngân sách GPU). COLR v1 và SVG **không** được vẽ: được nhận ra và đếm vào `glyphs_unsupported`, không vẽ hình đơn sắc sai.

### Kiểm thử và CI
- Test pixel và golden (hình đặc, bo góc, viền, viewport, RTL, emoji); CI chạy `check` (Ubuntu, Windows), `cargo-deny`, kiểm ranh giới module, kiểm CODEMAP và job `gpu-linux` (lavapipe, `MACON_REQUIRE_GPU=1`: test GPU bị bỏ qua thì job đỏ).
- Kiến trúc đã tách: `resource`, `gpu/`, `runtime/`, `text/`, `graphics/` (A1-A4), có `docs/CODEMAP.md` sinh tự động và `tools/check_boundaries.py`.

## Giới hạn đã biết

**Phần cứng và nền tảng**
- Số đo và kiểm tra chạy trên **một máy**: Windows 11, NVIDIA RTX 5060 + WARP (bộ vẽ phần mềm); CI thêm lavapipe trên một image Ubuntu. **GPU Intel/AMD: chưa kiểm** (không có phần cứng). macOS và Linux desktop thật: chưa kiểm.
- Golden sinh từ WARP trên Windows; lavapipe đo được lệch tối đa 1/255 (`docs/research/offscreen-golden.md`).
- Cửa sổ ở DPI khác 100% (máy đo chỉ có 1x), mất surface thật (đổi GPU, sleep/resume, đổi màn hình), minimize/khôi phục bằng tay: chưa kiểm tay (`docs/research/core-acceptance-status.md`).
- Phục hồi khi mất device chưa có: engine chỉ báo mất device (E4.4), không tạo lại GPU, atlas và cache glyph.
- Tạo nhiều GPU device đồng thời (17 luồng) từng treo, quay 100% CPU hoặc crash ngẫu nhiên; nguyên nhân gốc **chưa xác định**. Chỉ giảm nhẹ bằng một khoá toàn tiến trình tuần tự hoá việc tạo, `render` và huỷ của `OffscreenRenderer` (`offscreen.rs`; `docs/research/gpu-concurrency.md`). Đường cửa sổ KHÔNG dùng khoá này, nên cửa sổ + offscreen hoặc nhiều cửa sổ cùng lúc chưa được bảo vệ; đây là cách tránh, không phải sửa nguyên nhân. Ứng dụng nên tránh tạo nhiều device cùng lúc.

**Hiệu năng**
- Chế độ `Continuous` đo được khoảng **32 fps** trên máy đo vì chỉ có phiên Remote Desktop (32 Hz) và không có màn hình vật lý 60/120/144 Hz; chưa đo ở phiên console, chưa đo độ trễ nhập → hiển thị, VRAM thật, cảnh lớn. Không có máy tham chiếu: số đo chỉ để ghi nhận.
- Soak ngắn (60-322 s) trên cùng máy: RSS không tăng quá 2 MiB so với mức sau khởi động và bộ đếm tài nguyên phẳng (`docs/research/stress-long-run.md`). Chưa chứng minh gì về chạy hàng giờ hay về GPU khác.

**Vẽ 2D (E5) chưa hoàn tất**
- **Ảnh, path, gradient mới có phần CPU** (giải mã PNG có giới hạn và tay cầm ảnh, dựng và tessellate path bằng `lyon`, kiểu và bộ nội suy gradient). **Chưa có `Primitive` tương ứng** trong `DisplayList` (hiện chỉ có `Rect`, `Text`, `Viewport`, `Clip`), nên chưa vẽ được ảnh, path hay gradient lên màn hình.
- Clip mới có hình chữ nhật; clip bo góc/path chưa có.
- **MSAA chưa có** (mọi pipeline dùng `sample_count = 1`); cạnh của clip và hình không khử răng cưa theo cách đó.
- **Texture API công khai mới là spike**, chưa vào `main` (`docs/research/e4-texture-api-spike.md`: chỉ RGBA8, chỉ đường offscreen, chưa có đường cửa sổ). Chưa có `BufferHandle`, render target, mipmap.
- Chưa có custom render pass hoặc wgpu thô (`raw`, cần ADR).

**Chữ**
- Hướng đoạn `Ltr`/`Rtl` tường minh chưa hỗ trợ (chỉ tự động).
- COLR v1 và SVG emoji chưa vẽ; atlas emoji tĩnh 1024x1024, không tự lớn; font emoji hệ thống Linux/macOS/mobile chưa kiểm.
- Thai không có từ điển ngắt từ; font CJK đầy đủ và font hệ thống CJK chưa kiểm; Hangul không có trong font test; không có chữ dọc.
- Chưa có golden cho Devanagari/Thai. Chi tiết: `docs/research/e6b-text.md`.

**Đóng gói và chuỗi cung ứng**
- `cargo test` chạy **từ cây git (tag), không chạy từ `.crate`**: gói `.crate` loại thư mục `tests/` (font, golden) nên test đơn vị dùng `include_bytes!` không biên dịch được. `.crate` không được phát hành.
- Gói `.crate` không chứa `LICENSE-MIT`/`LICENSE-APACHE` (nằm ở gốc workspace); người dùng lấy mã từ tag git. Chi tiết: `docs/RELEASE_ALPHA_BETA.md` mục 1.
- Advisory **RUSTSEC-2026-0192** (`ttf-parser` 0.25.1 không còn được bảo trì; chưa có CVE, không có bản vá) được bỏ qua có điều kiện trong `deny.toml`. Đường duy nhất: `cosmic-text` → `fontdb` → `ttf-parser`. **Hạn xem lại: trước 2027-03-10.**
- Không có workflow phát hành; tag và pre-release tạo thủ công.

## Chưa có (dành cho `0.1.0-beta.1`)
E5 hoàn tất (ảnh, path, gradient lên màn hình, MSAA), Texture API công khai (ADR 0013), Hardware Acceptance trên phần cứng thật ngoài máy hiện có (Intel/AMD, DPI khác 100%, mất surface thật). Điều kiện đầy đủ: `docs/RELEASE_ALPHA_BETA.md` mục 0.

## Kiểm lại trước khi cắt
Chạy các lệnh ở mục 4 của `docs/RELEASE_ALPHA_BETA.md` trên đúng commit sẽ tag, và ghi lại kết quả thật vào đó. Khi cắt bản kế tiếp: viết lại tệp theo trạng thái thật của `main`, chuyển mục "Chưa phát hành" thành nội dung của bản đó, và gỡ mục này.
