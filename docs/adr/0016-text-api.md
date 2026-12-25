# ADR 0016 — Text API: font qua `Context`, font hệ thống, clipboard, đậm/nghiêng

- **Trạng thái:** Chấp nhận — 2026-12-13 (chủ dự án duyệt toàn bộ; xem mục 9.1). Riêng mục 10 (canh lề, hướng đoạn; sửa đổi 2026-12-24): **Chấp nhận — 2026-12-25 (chủ dự án duyệt)**
- **Ngày:** 2026-12-12
- **Phạm vi:**
  - Quyết định kiến trúc cho API chữ mà lớp UI (macon-ui) và ứng dụng terminal (macon-term) cần từ engine: dàn chữ qua `Context`, font tuỳ ứng dụng và font hệ thống ở đường cửa sổ, clipboard văn bản, chữ đậm và nghiêng, bật/tắt IME. Mục 3.
  - Chuỗi PR di chuyển cho các phần phá API (mục 5) và ánh xạ sang gói việc E-TXT1, E-TXT2, E-TXT3+, E-TXT4, E-TXT5 (mục 7).
  - **Không** có chữ ký nào được freeze. Mọi chữ ký ở mục 4 là **đề xuất**; mục nào đã tồn tại trong mã thì ghi rõ "đã có".
- Số dòng mã (`file:dòng`) tính tại commit `1f6d193` của `main`; có thể trôi theo thời gian. Đường dẫn không ghi gốc nằm trong `crates/macon-engine/src/`. Đường dẫn có gốc (`Cargo.toml`, `Cargo.lock`, `deny.toml`, `docs/…`, `tools/…`, `.github/…`, `crates/…`) tính từ gốc repo; riêng `tests/…` là `crates/macon-engine/tests/…`.
- Hành vi của crate ngoài đọc từ mã nguồn trong registry cục bộ, ghi **[crate phiên bản] `tệp:dòng`** (vd. [cosmic-text 0.19.0] `src/shape.rs:616-626`). Chưa chạy thử.
- Nguồn: bản nháp ADR "E-TXT" của PM (gọi tắt **[nháp]**) và kế hoạch gói việc engine cho macon-term (gọi tắt **[kế hoạch]**), cả hai là tài liệu PM, nằm ngoài repo này. Số liệu về repo macon-ui/macon-studio lấy từ [kế hoạch] (macon-ui `a0965f3`, macon-studio `dd8e0b8`), **không** kiểm lại được trong repo này.
- Người viết không chạy cargo, GPU hay test nào. Mọi khẳng định hành vi là đọc mã; điều chưa kiểm chứng được đánh dấu "chưa kiểm".

---

## 1. Bối cảnh — hiện trạng (đã đọc mã)

### 1.1 `Context` và hệ thống chữ

- `Context` giữ `pub(crate) text: &'a mut TextSystem` (`runtime/context.rs:16-23`, trường ở `:17`). API chữ công khai duy nhất của `Context` là `measure_text -> Size` (`runtime/context.rs:152-155`).
- **Một `TextSystem` dùng chung cho `Context` và bộ vẽ.** Cửa sổ: tạo `TextSystem::new()?` ở `platform/mod.rs:38`, đưa vào `Context` (`platform/mod.rs:117-124`), rồi vào `renderer.render(.., &mut self.text, ..)` (`platform/mod.rs:145-151`). Headless: tạo `TextSystem::new()?` ở `headless.rs:270`, đưa vào `Context::new` (`headless.rs:315-320`), rồi vào bộ vẽ (`headless.rs:352`).
- `runtime` được phép import `text` (đang làm ở `runtime/context.rs:13`); luật lớp chỉ cấm `platform`, `headless` và module GPU (`tools/check_boundaries.py:340-343`). Vì vậy `Context` uỷ quyền cho `TextSystem` không cần trait nội bộ.
- `TextSystem::layout_text(text, style, spans) -> Result<TextLayout, TextLayoutError>` đã công khai (`text/layout.rs:317-342`). `TextLayout` sở hữu dữ liệu qua `Arc` (`text/layout.rs:104-120`), có `caret_rect`/`hit_test`/`selection_rects` (`text/caret.rs:282,316,377`). `TextLayoutError` đã `#[non_exhaustive]` (`text/layout.rs:55-57`).
- Hệ quả: ô nhập của macon-ui muốn caret/hit-test phải tự giữ một `TextSystem` thứ hai. Font nạp vào hệ thống thứ hai **không** dùng được ở bộ vẽ: `FontId` mang `owner` (`text/font.rs:22-26`), id của hệ thống khác bị coi là "không có font" (`text/font.rs:57`, `text/font.rs:193-198`).

### 1.2 Font: nạp, generic, font hệ thống

- `TextSystem::load_font(Vec<u8>)` nạp font từ bộ nhớ, tính vào ngân sách byte riêng (mặc định 256 MiB, tối đa 1024 font: `text/font.rs:13,17,133-144`). Mỗi lần nạp xoá bộ nhớ đệm bố cục (`text/font.rs:160`).
- **Lỗi đã có:** font nạp **đầu tiên** được gán làm sans/serif/mono cho **mọi** hệ thống (`text/font.rs:164-172`), trái với rustdoc chỉ nói hệ thống `deterministic()` (`text/font.rs:129-131`). Ở đường cửa sổ, ứng dụng nạp icon font đầu tiên thì toàn bộ chữ `SansSerif` thành icon.
- `font_by_name(name)` chỉ tìm trong font đã nạp bằng bytes (`text/font.rs:177-182`, lặp `self.loaded`). Không có cách lấy `FontId` cho font hệ thống theo tên. Rustdoc của `FontFamily` ghi rõ giới hạn này (`text/font.rs:31-34`: tên font tuỳ ý của hệ thống chưa hỗ trợ, muốn dùng thì nạp từ bộ nhớ).
- `FontFamily` là `enum` `Copy`, **không** `#[non_exhaustive]` (`text/font.rs:35-46`).
- `TextSystem::new()` dùng `FontSystem::new()` (`text/mod.rs:71-79`), hàm này đặt generic cứng: mono `"Noto Sans Mono"`, sans `"Open Sans"`, serif `"DejaVu Serif"` ([cosmic-text 0.19.0] `src/font/system.rs:203-206`). Trên Windows cài mặc định không có ba họ này (đã kiểm trên một máy Windows 11; chưa kiểm mọi bản Windows) ⇒ truy vấn generic ở `primary_font` (`text/font.rs:296-310`) trả `None`, và cosmic-text rơi về danh sách dự phòng Windows bắt đầu bằng `Segoe UI` ([cosmic-text 0.19.0] `src/font/fallback/windows.rs:29-38`), là font **tỉ lệ**. Hệ quả: `FontFamily::Monospace` trên Windows hiện **không** đơn cách; `SansSerif` chạy nhờ dự phòng.
- `with_font_data` hứa cả ba generic trỏ về font được nạp (`text/mod.rs:97-104`); hứa này dựa vào việc tự gán ở `text/font.rs:164-172`.

### 1.3 Kiểu chữ, cache, báo cáo glyph

- `TextStyle` chỉ có `size`, `family`, `max_width`; `#[derive(Debug, Clone, Copy, PartialEq)]`, trường `pub`, **không** `#[non_exhaustive]` (`text/style.rs:13-22`). Builder hiện có: `new` (`:26`), `wrapped` (`:36`), `family` (`:43`), không theo quy ước `with_*` của G0 (ADR 0014 mục 6.2, mục 7).
- `Span` (`range`, `size`, `color`) không `#[non_exhaustive]` (`text/layout.rs:18-27`); builder `new`/`with_size`/`with_color` (`text/layout.rs:29-52`). Có một literal `Span { .. }` trong test của engine (`crates/macon-engine/tests/text_layout.rs:200`).
- Shaping chỉ đặt họ font: `Attrs::new().family(family)` (`text/shaping.rs:46`); `FontFamily::Font(id)` được dàn qua **tên họ** (`text/shaping.rs:42-44`), nên fontdb có thể chọn face khác trong cùng họ.
- Khoá bộ nhớ đệm `LayoutKey` không có weight/style (`text/cache.rs:16-23`); bộ nhớ đệm 64 mục, tìm tuyến tính (`text/cache.rs:6`, `:55-61`).
- Báo cáo glyph so face của từng glyph với `primary_font(family)` (`text/report.rs:36-49`, gọi ở `text/layout.rs:242,278`); `primary_font` truy vấn fontdb với weight/style mặc định (`text/font.rs:296-310`). Chế độ `Strict` từ chối khi có glyph dự phòng (`text/layout.rs:327-339`).
- `GlyphReport` và `TextStats` **không** `#[non_exhaustive]` (`text/report.rs:9-17`, `:20-33`): thêm trường là phá.
- cosmic-text 0.19.0: có `Attrs::style`/`Attrs::weight` ([cosmic-text 0.19.0] `src/attrs.rs:341,347`); khoá glyph đã có `font_weight` ([cosmic-text 0.19.0] `src/glyph_cache.rs:31`). Cờ glyph chỉ có `FAKE_ITALIC`, `DISABLE_HINTING`, `PIXEL_FONT` ([cosmic-text 0.19.0] `src/glyph_cache.rs:5-15`) ⇒ **có nghiêng giả, không có đậm giả**. Nghiêng giả tự bật khi face không nghiêng mà `Attrs` đòi nghiêng ([cosmic-text 0.19.0] `src/shape.rs:616-626`); bộ rasterize swash xử lý cờ này ([cosmic-text 0.19.0] `src/swash.rs:70,117`).
- fontdb 0.23.0 có `FaceInfo::monospaced`, đọc từ bảng `post` ([fontdb 0.23.0] `src/lib.rs:854-855`, `:1178`).

### 1.4 Clipboard và IME

- Engine không có clipboard. winit 0.30.13 cũng không ([winit 0.30.13] `src/event_loop.rs:622`, chỉ có ghi chú TODO).
- `Commands` (lệnh hoãn, áp sau `App::event`) có `redraw`, `exit`, `clear`, `list`, `cursor`, `mode`, `ime_area`, `budget` (`runtime/loop_state.rs:69-80`); cửa sổ áp ở `platform/mod.rs:131-140`.
- `PlatformEvent` đã `#[non_exhaustive]` (`runtime/event.rs:109-110`) ⇒ thêm biến thể là cộng thêm. Có `FocusChanged(bool)` (`runtime/event.rs:176-177`, phát ở `platform/mod.rs:310-311`), `Key` (`runtime/event.rs:146`), `PointerButton` (`runtime/event.rs:130`).
- IME luôn bật: `window.set_ime_allowed(true)` (`platform/mod.rs:105`). winit ghi: khi IME được phép, trong pha preedit cửa sổ không nhận `KeyboardInput`; trên X11 bật IME tắt báo dead key; mặc định là **không** cho phép ([winit 0.30.13] `src/window.rs:1260-1283`). `ImePurpose` không hỗ trợ trên Windows/X11/macOS ([winit 0.30.13] `src/window.rs:1292`).

### 1.5 Ràng buộc chính sách

- `unsafe_code = "forbid"` cấp workspace (`Cargo.toml:15`, có ghi chú "Chưa chốt giữa forbid và deny"). `forbid` không cho `#[allow]` cục bộ.
- Giấy phép: `deny.toml:9-18` chỉ cho phép `MIT`, `Apache-2.0`, `Apache-2.0 WITH LLVM-exception`, `BSD-2-Clause`, `BSD-3-Clause`, `ISC`, `Unicode-3.0`, `Zlib`; "Thêm mục mới phải có lý do trong PR" (`deny.toml:8`); chính sách gốc là ADR 0007 (`deny.toml:2`, chưa có văn bản trong repo, xem `docs/adr/README.md`).
- Kiểu `wgpu`/`winit` không lộ ở API công khai; kiểu cosmic-text không lộ ra ngoài `text` (`text/mod.rs:1`); API riêng của OS chỉ ở `platform` (`tools/check_boundaries.py`).
- Đổi hợp đồng công khai cần ADR được duyệt trước; mỗi thay đổi phá phải đi qua bump `rev` ở macon-ui (ADR 0014 ràng buộc 8, mục 2).
- Bản đã phát hành: tag `v0.1.0-alpha.1` trỏ `218c7fc` (`docs/RELEASE_NOTES.md:3`). macon-ui hiện ghim engine `1f6d193` (theo [kế hoạch]).

---

## 2. Bối cảnh — nhu cầu

| # | Nhu cầu | Ai cần | Hiện trạng | Mục |
|---|---|---|---|---|
| N1 | Caret, hit-test, vùng chọn trên **cùng** hệ thống chữ với bộ vẽ | macon-ui (ô nhập, U8) | Phải giữ `TextSystem` thứ hai (1.1) | QĐ-1 |
| N2 | Nạp font tuỳ ứng dụng (icon font, font Việt) vào hệ thống chữ **của vòng lặp cửa sổ** | macon-ui, macon-term | `Context.text` là `pub(crate)`; không có cách (1.1) | QĐ-2, QĐ-4 |
| N3 | Font đơn cách thật (Cascadia Mono/Consolas) cho lưới terminal; đổi font lúc chạy theo cài đặt | macon-term | `Monospace` trên Windows ra Segoe UI (tỉ lệ); không lấy được font hệ thống theo tên (1.2) | QĐ-3, QĐ-5 |
| N4 | Kiểm một font có đơn cách không (từ chối font tỉ lệ cho lưới) | macon-term | Không có | QĐ-3 |
| N5 | Chạy headless tất định có chữ (test app, golden) | macon-ui, macon-term | `headless::run` luôn dùng `TextSystem::new()` (`docs/SDK.md:238,241`) | QĐ-6 |
| N6 | Clipboard văn bản: chép/dán (Ctrl+Shift+C/V, menu, chuột giữa), OSC 52 có kiểm soát | macon-term, macon-ui | Không có (1.4); app đang tự cài phần riêng của OS | QĐ-8, QĐ-9 |
| N7 | Chữ đậm thật (SGR 1; tiêu đề UI) | macon-term, macon-ui, macon-studio (đang giả đậm bằng vẽ hai lần, theo [nháp]) | Không có weight (1.3) | QĐ-10 |
| N8 | Chữ nghiêng (SGR 3) | macon-term | Không có | QĐ-11 |
| N9 | Tắt IME khi không có ô nhập (phím tắt không bị bộ gõ nuốt) | macon-ui, macon-term | IME luôn bật (1.4) | QĐ-13 |

Quyết định trước đó của chủ dự án (sổ trạng thái PM, ngoài repo, trích theo [nháp]): bổ sung API engine, tối thiểu `Context::layout_text`, **trước** U8; không duy trì hai `TextSystem` lâu dài; clipboard/đậm/IME là WP engine riêng.

**Phi mục tiêu:** không đổi đường vẽ chữ (atlas, rasterize); không rich text đầy đủ (weight/style theo span, gạch chân, ellipsis); không clipboard ảnh/HTML/primary selection X11; không kéo thả; không `ImePurpose`; không gỡ `TextSystem` công khai (offscreen/golden vẫn dùng trực tiếp); không đổi bộ nhớ đệm bố cục (thuộc E-PERF-TXT, không cần ADR). *Sửa đổi 2026-12-24 (đề xuất, chờ duyệt): bỏ "căn lề" và "không hướng BiDi tường minh" khỏi danh sách này; lý do ở mục 10.*

---

## 3. Quyết định

Mỗi QĐ ghi: phương án, phương án được **khuyến nghị**, có phá API hay không. "Phá" = mã hợp lệ ngoài crate có thể không biên dịch nữa; "đổi hành vi" = vẫn biên dịch nhưng kết quả khác.

### Bảng tóm tắt

| QĐ | Chủ đề | Khuyến nghị | Phá API? | Đổi hành vi? | WP |
|---|---|---|---|---|---|
| QĐ-1 | Dàn chữ qua `Context` | `Context::layout_text` uỷ quyền | Không | Không | E-TXT1 |
| QĐ-2 | Font vào hệ thống chữ của vòng lặp | Các phương thức font trên `Context`, có hiệu lực ngay | Không | Không | E-TXT2 |
| QĐ-3 | Font hệ thống theo tên | `system_font(name)` + `is_monospace(id)` | Không | Không | E-TXT2 |
| QĐ-4 | Tự gán generic khi nạp font đầu | Chỉ với hệ thống không có font hệ thống | Không | **Có** | E-TXT2 |
| QĐ-5 | Generic mặc định trên Windows | Đặt theo font có thật (tuỳ chọn, duyệt riêng) | Không | **Có** | E-TXT2 |
| QĐ-6 | Headless tất định có chữ | `HeadlessRunner::with_text_system` | Không | Không | E-HEADLESS-INPUT |
| QĐ-7 | Ngân sách font | Giữ ngân sách font riêng; font hệ thống không tính byte | Không | Không | E-TXT2 |
| QĐ-8 | Clipboard: phạm vi và hình dạng API | Văn bản; ghi = lệnh hoãn; đọc = yêu cầu → sự kiện; cổng cử chỉ + focus | Không | Không | E-TXT4 |
| QĐ-9 | Clipboard: cài đặt và giấy phép | **(A)** `arboard` + ngoại lệ BSL-1.0 cho đúng 2 crate — **chủ dự án duyệt** | Không | Không | E-TXT4 |
| QĐ-10 | Chữ đậm | `FontWeight` + `TextStyle.weight`; `#[non_exhaustive]` cho `TextStyle`, `Span` | **Có** | Có (báo cáo glyph) | E-TXT3+ |
| QĐ-11 | Chữ nghiêng | `FontStyle` + `TextStyle.style` — **mở rộng phạm vi, chủ dự án đồng ý** | Cùng lần phá QĐ-10 | Không | E-TXT3+ |
| QĐ-12 | Đổi tên builder `TextStyle` | `with_family`/`with_max_width`; tên cũ `#[deprecated]` ở PR phá | **Có** (cảnh báo thành lỗi dưới `-D warnings`) | Không | E-TXT3+ |
| QĐ-13 | Bật/tắt IME | `Context::set_ime_allowed`; mặc định giữ `true` | Không | Không | E-TXT5 |

Ánh xạ số của [nháp] (để tài liệu PM cũ còn tra được): [nháp] QĐ 1–2 → QĐ-1; QĐ 3 → QĐ-2; QĐ 4 → QĐ-6; QĐ 5 → QĐ-4; QĐ 6 → QĐ-7; QĐ 7 → QĐ-10, QĐ-12; QĐ 8–10 → QĐ-8, QĐ-9; QĐ 11 → QĐ-13; QĐ 12 → mục 9. QĐ-3, QĐ-5, QĐ-11 là mới (từ [kế hoạch]).

### QĐ-1 — `Context` dàn chữ (E-TXT1)

- **(A) `Context::layout_text(&mut self, text, style, spans)` uỷ quyền một dòng cho `self.text.layout_text(..)`** — khuyến nghị. Cùng chữ ký với `TextSystem::layout_text` (`text/layout.rs:317-322`), nên UI viết một đường cho cả offscreen lẫn cửa sổ. Không đổi chỗ dựng `Context` (trường `text` đã có). `TextLayout` không mang lifetime của `Context` (`text/layout.rs:104-120`) nên UI giữ được qua nhiều sự kiện; sau khi đổi font (QĐ-2) bố cục cũ là ảnh chụp cũ, UI phải dàn lại.
- (B) Trait công khai `TextService` cho `TextSystem` và `Context`. Loại: trait công khai khó tiến hoá (thêm phương thức phá impl bên ngoài, trừ khi sealed; sealed thì không giả lập được). UI tự bọc (A) trong trait của UI.
- (C) `Context::text_system(&mut self) -> &mut TextSystem`. Loại: toàn bộ bề mặt `TextSystem` thành hợp đồng của `Context`; `&mut` cho phép thay cả hệ thống (`*ctx.text_system() = TextSystem::deterministic()`), làm đổi `owner` (`text/mod.rs:59`) và mọi `FontId` đã cấp âm thầm thành "lạ".
- Lưu ý đã biết: `layout_text` dàn ở scale 1 (`text/layout.rs:332`), bộ vẽ dàn lại ở scale vật lý (`gpu/text_render.rs:325`) ⇒ ở HiDPI caret có thể lệch glyph vẽ tới khoảng làm tròn; **chưa đo** (tiêu chí E-TXT1, mục 6). UI gọi nhiều làm tăng áp lực lên bộ nhớ đệm 64 mục (1.3); đo bằng `TextStats::shapes`.

### QĐ-2 — Font vào hệ thống chữ của vòng lặp (E-TXT2)

- **(A) Phương thức uỷ quyền trên `Context`, có hiệu lực ngay** (tiền lệ `cancel_timer`, `runtime/context.rs:81-84`): `load_font`, `font_by_name`, `set_generic`, `set_font_config`, cùng `system_font`, `is_monospace` của QĐ-3 — khuyến nghị. Đổi font được cả lúc chạy (terminal đổi font theo cài đặt). Thêm từng phương thức, không lộ cả `TextSystem`.
  - Vòng đời `FontId`: hệ thống chữ của vòng lặp sở hữu; id hợp lệ cho mọi `TextStyle`/`DisplayList` trong cùng lần `platform::run`/`headless::run`; không có API gỡ font.
  - Mỗi lần nạp/đổi generic/đổi cấu hình xoá bộ nhớ đệm (`text/font.rs:160,233,266`) ⇒ khung kế tiếp shape lại mọi chuỗi. Rustdoc khuyến nghị nạp ở sự kiện đầu.
- (B) `platform::run_with_text(config, text: TextSystem, app)`: ứng dụng dựng và nạp font trước khi chạy. Ưu: không xoá cache giữa chừng; đối xứng với QĐ-6. Nhược: không đổi font lúc chạy được (terminal cần); không đưa được vào `WindowConfig` (`TextSystem` không `Clone`, còn `WindowConfig` derive `Clone, PartialEq`, `runtime/event.rs:21`). **Không chọn bây giờ**; có thể thêm sau vì là cộng thêm.
- (C) `Context::text_system()`: loại, như QĐ-1 (C).

### QĐ-3 — Font hệ thống theo tên, kiểm đơn cách (E-TXT2)

- **(A) `TextSystem::system_font(&mut self, family_name) -> Option<FontId>` và `TextSystem::is_monospace(&self, id) -> Option<bool>`**, có bản uỷ quyền trên `Context` — khuyến nghị.
  - `system_font` truy vấn face **hệ thống** (đã có trong cơ sở font của `TextSystem::new()`; không quét lại đĩa) theo tên họ, so khớp chính xác như fontdb; cấp `FontId` qua cơ chế `owner`/`loaded` có sẵn (`text/font.rs:22-26,185-198`). Gọi lại cùng tên trả cùng id. **Không** tính byte vào ngân sách font (hệ điều hành sở hữu tệp), **có** tính vào `MAX_FONTS`. Trả `None` nếu không có họ đó, nếu hệ thống tạo bằng `deterministic()` (không có font hệ thống), hoặc đã chạm `MAX_FONTS`. **Không bao giờ** tự gán generic.
  - Vì shaping dàn `FontFamily::Font(id)` qua tên họ (`text/shaping.rs:42-44`), khi có QĐ-10/QĐ-11 fontdb tự chọn face đậm/nghiêng trong họ đó (vd. Consolas có đủ bốn face thường/đậm/nghiêng/đậm-nghiêng trên Windows; việc fontdb chọn đúng face là **chưa kiểm**).
  - Quy tắc nhất quán cho id và tên (đã làm ở PR E-TXT2): (1) `FontId` là danh tính FACE; `FontFamily::Font(id)` dàn đúng face của id khi face đó khác các face cùng họ ở weight/kiểu/độ giãn. cosmic-text không chọn face theo id, nên hai face trùng cả họ lẫn ba thuộc tính là GIỚI HẠN đã biết (rustdoc `FontFamily`, `set_generic`); `validate` và bộ đếm dự phòng dùng cùng truy vấn với lúc dàn nên không đếm nhầm. (2) `font_by_name` khi trùng tên giữa font app nạp và font hệ thống: font ỨNG DỤNG thắng, `system_font(name)` vẫn trả id hệ thống riêng. (3) Khi đủ `MAX_FONTS`, vẫn tra lại được face đã có id, kể cả qua tên họ khác của face đó.
  - `is_monospace` trả `Some(true)` nếu face khai đơn cách (`FaceInfo::monospaced`, bảng `post`); `None` nếu id lạ. Font hỏng có thể khai sai; app terminal nên tự đo thêm (`measure("iiii") == measure("MMMM")`).
  - Sửa rustdoc `FontFamily` (`text/font.rs:31-34`): font hệ thống theo tên nay hỗ trợ qua `system_font`; cảnh báo về font biểu tượng (Wingdings) giữ lại, vì app chọn tường minh.
- (B) Giữ hiện trạng: app tự đọc tệp font (vd. thư mục font của Windows) rồi `load_font`. Loại: app phải biết đường dẫn theo nền tảng; tốn ngân sách byte; nạp bản sao thứ hai của font đã có trong cơ sở font; dễ dính lỗi QĐ-4.
- (C) Thêm biến thể `FontFamily::Name(String)`. Loại: `FontFamily` là `Copy` và không `#[non_exhaustive]` (`text/font.rs:35-46`) ⇒ phá hai lần (bỏ `Copy`, thêm biến thể); `TextStyle` (`Copy`) cũng mất `Copy`.
- Câu hỏi phụ (mục 9, Q6): trả `Option` (theo [kế hoạch]) hay `Result<FontId, Error>` để phân biệt "không có" với "chạm `MAX_FONTS`". Khuyến nghị giữ `Option` (chạm 1024 font gần như không xảy ra), ghi rõ trong rustdoc.

### QĐ-4 — Sửa tự gán generic khi nạp font đầu (E-TXT2, **đổi hành vi**)

- **(A) Chỉ tự gán khi hệ thống không có font hệ thống** (tạo bằng `deterministic()`): thêm cờ nội bộ `has_system_fonts` đặt ở `TextSystem::new()` (`text/mod.rs:71-79`); `load_font` chỉ chạy nhánh `text/font.rs:164-172` khi cờ tắt — khuyến nghị. Khớp rustdoc hiện có (`text/font.rs:129-131`); giữ hứa của `with_font_data` (`text/mod.rs:97-104`).
- (B) Giữ nguyên, chỉ sửa rustdoc. Loại: lỗi "icon font chiếm `SansSerif`" ở đường cửa sổ là bẫy chắc chắn gặp khi có QĐ-2.
- (C) Bỏ hẳn tự gán, cho `with_font_data` tự gán tường minh. Loại: phá hành vi của mọi mã `deterministic()` + `load_font` hiện có (test, golden của người dùng).
- Ai bị ảnh hưởng: mã gọi `TextSystem::new()` rồi `load_font` và **dựa vào** việc font đầu thành generic. Trong repo: các test dùng `TextSystem::new()` không gọi `load_font` sau đó; test gọi `load_font` trong `text/tests.rs` dùng `deterministic()` (đã grep ở `1f6d193`). macon-ui không nạp font (theo [kế hoạch]). Cách giữ hành vi cũ: gọi `set_generic(…, id)` ngay sau `load_font`. Ghi vào `docs/RELEASE_NOTES.md` mục "Thay đổi hành vi".

### QĐ-5 — Generic mặc định theo font có thật trên Windows (E-TXT2, tuỳ chọn, **đổi hành vi**)

- **(A) Ở `TextSystem::new()` trên Windows, đặt generic theo họ có thật**: sans = `Segoe UI`; mono = `Cascadia Mono`, nếu không có thì `Consolas`; serif = `Times New Roman`; mỗi họ chỉ đặt khi có trong cơ sở font. Linux/macOS giữ mặc định của cosmic-text — khuyến nghị, **duyệt riêng** (có thể bác mà không ảnh hưởng các QĐ khác).
  - Lợi: mọi app có `Monospace` đơn cách mà không viết mã; `primary_font` trả `Some` nên báo cáo glyph và `Strict` hoạt động đúng trên Windows (hiện `primary_font` trả `None`, 1.2).
  - Đổi hành vi: `Monospace` đổi từ Segoe UI (dự phòng, tỉ lệ) sang Cascadia Mono/Consolas — đây là sửa lỗi; `SansSerif` gần như không đổi (vốn ra Segoe UI qua dự phòng); `layout_text`/`validate` ở `Strict` với generic trước đây trả lỗi `FontUnavailable`, sau có thể `Ok`. Không ảnh hưởng golden (golden dùng `deterministic()`).
- (B) Không làm; app tự `set_generic(Monospace, system_font("Consolas")?)`. Rẻ, nhưng mọi app phải tự biết.
- Chưa có golden cửa sổ để so ảnh trước/sau; kiểm bằng test CPU (đo `"iiii"` = `"MMMM"`) trên Windows.
- **Đã làm ở PR E-TXT2** (chủ dự án duyệt Q2, mục 9.1): `TextSystem::new()` trên Windows gọi `apply_default_generics` với bảng `WINDOWS_DEFAULT_GENERICS` (`text/font.rs`); logic chọn ứng viên được test trên mọi nền bằng danh sách họ giả, phần dùng font thật là test `#[cfg(windows)]` trong `tests/text_system_font.rs`.

### QĐ-6 — Headless tất định có chữ (E-HEADLESS-INPUT)

- **(A) Builder `HeadlessRunner::new(config).with_text_system(text).run(app, on_frame)`**, `headless::run` giữ nguyên chữ ký và bằng `HeadlessRunner::new(config).run(..)` — khuyến nghị. Builder này cũng mang kịch bản input của E-HEADLESS-INPUT.
- (B) Hàm tự do `headless::run_with_text(config, text, app, on_frame)` ([nháp]). Đơn giản, nhưng mỗi tuỳ chọn mới lại thêm một hàm.
- (C) Thêm trường vào `HeadlessConfig`. Loại: `HeadlessConfig` derive `Copy` (`headless.rs:47-49`); `TextSystem` không `Copy` ⇒ phải bỏ `Copy` (phá).
- Nếu chủ dự án chưa duyệt QĐ-6, WP E-HEADLESS-INPUT bỏ `with_text_system` ra, không chặn phần kịch bản.

### QĐ-7 — Ngân sách font

- Giữ ngân sách font **riêng** (256 MiB, 1024 font; `text/font.rs:13,17`), không gộp vào `ResourceBudget` ở Alpha/Beta. Font hệ thống lấy bằng `system_font` không tính byte (như `TextStats::system_font_bytes` hiện nay: `text/report.rs:28-30`) nhưng tính vào `MAX_FONTS`. Có thể thêm `Context::set_font_byte_budget` sau (cộng thêm); không nằm trong E-TXT2.

### QĐ-8 — Clipboard: phạm vi và hình dạng API (E-TXT4)

- **Phạm vi:** chỉ văn bản UTF-8, đọc và ghi. Không ảnh, HTML, primary selection X11.
- **Ghi = lệnh hoãn:** `ctx.set_clipboard_text(text)` ghi vào `Commands` (`runtime/loop_state.rs:69-80`), áp sau `event` như `set_cursor` (`platform/mod.rs:134-136`); lần gọi cuối trong một sự kiện thắng. Kiểm độ dài ngay (trả `Err(TooLarge)` đồng bộ). Chỉ áp khi cửa sổ đang focus.
- **Đọc = yêu cầu → sự kiện:** `ctx.request_clipboard_text()`; vòng lặp phát `PlatformEvent::ClipboardText(Result<String, ClipboardError>)` ngay sau sự kiện hiện tại. Lý do: đọc clipboard X11/Wayland là hỏi tiến trình khác, có thể chờ; hình dạng này giữ được khả năng chuyển việc đọc sang luồng nền về sau mà không đổi API. Ở E-TXT4, việc đọc vẫn chạy **đồng bộ trên luồng vòng lặp** sau `event` (không tuyên bố là không chặn).
  - Phương án đồng bộ `ctx.clipboard_text() -> Result<String, ClipboardError>`: đơn giản hơn cho UI, nhưng đóng đinh việc chặn trong `App::event` và cần trait dịch vụ nội bộ trong `runtime`. Không chọn.
- **Cổng cử chỉ người dùng + focus (quyền riêng tư):** engine chỉ phục vụ đọc khi yêu cầu được gửi trong lúc xử lý `Key` hoặc `PointerButton` (cả nhấn lẫn nhả) **và** cửa sổ đang focus (theo `FocusChanged` cuối cùng; chưa nhận `FocusChanged` nào thì coi là có focus). Ngược lại trả `Err(NotAllowed)`. Hệ quả cho terminal: dán bằng phím tắt hoặc chuột giữa được phép; chương trình trong terminal xin đọc qua OSC 52 (không có cử chỉ) bị từ chối ở engine — app vẫn tự quyết chính sách ghi OSC 52.
- **Không log nội dung clipboard**; `Debug` của lỗi không chứa nội dung.
- **Giới hạn:** `MAX_CLIPBOARD_TEXT_BYTES = 16 MiB` cho cả đọc và ghi (đề xuất; chủ dự án chốt).
- **Headless:** clipboard trong bộ nhớ, bắt đầu rỗng; đọc khi rỗng trả `Err(NotText)` — **khác [kế hoạch]** (trả chuỗi rỗng) để giống đường cửa sổ khi clipboard hệ thống không có văn bản. Cùng cổng cử chỉ (sự kiện từ kịch bản input); headless coi như luôn có focus. Không chạm clipboard hệ thống.
- **Lớp:** mã OS chỉ ở `platform` (`platform/clipboard.rs` mới); `runtime` chỉ giữ lệnh, cờ cử chỉ và kiểu lỗi; `pub(crate) trait ClipboardBackend` cho `platform` và `headless` cài.
- **Phạm vi mốc:** clipboard không nằm trong mốc Beta hiện tại và bị loại khỏi U8 của macon-ui (theo [nháp]). Đưa E-TXT4 vào trước Beta hay không là quyết định của chủ dự án (mục 9, Q3). macon-term có cách vòng (tự cài trong crate riêng của app), nên E-TXT4 không chặn MVP của app.

### QĐ-9 — Clipboard: cài đặt và giấy phép (E-TXT4) — **CHỦ DỰ ÁN PHẢI DUYỆT**

QĐ này đổi chính sách giấy phép (`deny.toml`) hoặc chính sách `unsafe` của workspace. Không WP nào được merge phần clipboard trước khi chủ dự án chọn.

| | (A) `arboard` 3.7 + ngoại lệ BSL-1.0 cho đúng 2 crate | (B) Engine tự cài Win32 bằng `windows-sys` | (C) Không làm ở engine |
|---|---|---|---|
| Mã `unsafe` trong engine | Không | Có (ước lượng ~150 dòng cho Windows) | Không (ở app) |
| Chính sách phải đổi | `deny.toml`: thêm `exceptions` BSL-1.0 cho `clipboard-win`, `error-code` | `Cargo.toml:15`: hạ `unsafe_code` từ `forbid` xuống `deny` cho **cả workspace** (`forbid` không cho `#[allow]` cục bộ), rồi `#[allow(unsafe_code)]` trong `platform/clipboard.rs` | Không |
| Giấy phép | `arboard` `MIT OR Apache-2.0` ([arboard 3.7.0] `Cargo.toml:29`). Trên Windows kéo `clipboard-win` 5.x ([arboard 3.7.0] `Cargo.toml:156-158`) và `error-code` 3.x, cả hai **`BSL-1.0`** ([clipboard-win 5.5.0] `Cargo.toml:37`; [error-code 3.4.0] `Cargo.toml:31`). BSL-1.0 được OSI duyệt, dễ dãi, không bắt ghi công trong bản nhị phân | Chỉ MIT/Apache | — |
| Linux | X11 có sẵn qua `x11rb` 0.13 (đã có trong `Cargo.lock:2759` qua winit); Wayland thuần cần feature `wayland-data-control` (kéo `wl-clipboard-rs`, giấy phép **chưa kiểm**) — không bật ⇒ chỉ chạy qua XWayland (chưa kiểm) | Phải tự viết X11 selection (luồng giữ selection, nhiều trăm dòng) — thực chất viết lại `arboard` | — |
| Công, rủi ro | Thấp | Cao; đổi chính sách kiến trúc cần ADR riêng | 0 ở engine; macon-ui và app khác không có clipboard |

**Khuyến nghị: (A).** Giữ `forbid`; **không** thêm `BSL-1.0` vào `allow` chung, chỉ ngoại lệ theo tên crate:

```toml
# deny.toml, mục [licenses] — ĐỀ XUẤT, chưa áp dụng.
# Lý do: arboard (MIT OR Apache-2.0) kéo hai crate BSL-1.0 trên Windows; xem ADR 0016 QĐ-9.
exceptions = [
    { name = "clipboard-win", allow = ["BSL-1.0"] },
    { name = "error-code",    allow = ["BSL-1.0"] },
]
```

```toml
# crates/macon-engine/Cargo.toml — ĐỀ XUẤT
arboard = { version = "3.7", default-features = false }
```

- `default-features = false` vì mặc định bật `image-data` kéo crate `image` ([arboard 3.7.0] `Cargo.toml:34-42`).
- Cần kiểm khi làm (chưa kiểm): cú pháp `exceptions` với cargo-deny bản cục bộ và bản của CI; `deny.toml:5` đặt `all-features = true` (bật mọi feature của crate trong workspace, không phải của phụ thuộc — chưa kiểm với `arboard`); `arboard` có kéo thêm một bản `windows-sys` nữa không (`cargo tree`).
- Ngoại lệ gắn theo tên, không theo phiên bản: bản sau của hai crate đổi giấy phép thì `cargo deny` vẫn báo (vì giấy phép mới không khớp `allow` của ngoại lệ) — đây là hành vi mong muốn.
- Nếu chủ dự án **bác (A)**: chọn (C) (giữ cách vòng của app) cho tới khi có ADR riêng về `unsafe`. Không khuyến nghị (B).

### QĐ-10 — Chữ đậm (E-TXT3+, **phá API**)

- **Chọn:** kiểu mới của engine `FontWeight(u16)` (kẹp 1..=1000; hằng `THIN`…`BLACK`, `NORMAL = 400`, `SEMIBOLD = 600`, `BOLD = 700`); **không** lộ `fontdb::Weight` (`text/mod.rs:1`). Weight theo **cả kiểu** (`TextStyle.weight`); weight theo span để sau vì làm tách lần shaping (`text/layout.rs:15-17`).
- Cài đặt: `Attrs::weight(..)` ở `text/shaping.rs:46`; `LayoutKey` thêm weight (`text/cache.rs:16-23`), nếu không bộ nhớ đệm trả bố cục thường cho chữ đậm; `primary_font(family, weight, style)` truy vấn có weight (`text/font.rs:296-310`), nếu không glyph từ face Bold bị đếm "dự phòng" và `Strict` từ chối mọi chữ đậm (`text/layout.rs:327-339`). Atlas đã khoá theo `CacheKey` có `font_weight` (1.3) nên tự phân biệt.
- **Không có đậm giả** (cosmic-text không có, 1.3): font thiếu face đậm thì vẽ face gần nhất (thường là Regular), **âm thầm**. Không thêm bộ đếm vì `GlyphReport`/`TextStats` không `#[non_exhaustive]` (thêm trường là phá); ghi vào `docs/SDK.md`. Có đưa hai struct này vào chuỗi G0 hay không: mục 9, Q9.
- **Phá:** thêm trường `pub weight` vào `TextStyle` phá mọi struct literal `TextStyle { .. }` và pattern đủ trường ngoài crate. Đi kèm, cùng một PR: `#[non_exhaustive]` cho `TextStyle` và `Span`, để chỉ phá **một lần** và lần thêm trường sau không phá nữa. Chuỗi di chuyển: mục 5.
- Phương án loại: (b) hàm `TextStyle::bold()` trả kiểu mới mà không thêm trường — không có chỗ chứa weight; (c) kiểu song song `TextStyleEx` — hai kiểu cho cùng khái niệm, mọi API chữ phải nhân đôi.

### QĐ-11 — Chữ nghiêng (E-TXT3+) — **MỞ RỘNG PHẠM VI, CẦN CHỦ DỰ ÁN ĐỒNG Ý**

- [nháp] chỉ có đậm; nghiêng là yêu cầu của macon-term (SGR 3). Đề xuất gộp vào **cùng** PR phá với QĐ-10 để không phá lần hai.
- Kiểu mới `FontStyle { Normal, Italic, Oblique }`, `#[non_exhaustive]`, `Default = Normal`; trường `TextStyle.style`.
- Chi phí thấp: `Attrs::style(..)` có sẵn; face không nghiêng thì cosmic-text tự bật nghiêng giả và swash xử lý (1.3). `LayoutKey` và `primary_font` nhận thêm style như weight.
- Giới hạn: nghiêng giả nghiêng glyph khi rasterize, **không** nghiêng hình caret/vùng chọn (`caret_rect` vẫn thẳng); chất lượng nghiêng giả chưa xem bằng mắt.
- Nếu chủ dự án **không** đồng ý: PR phá vẫn thêm `#[non_exhaustive]` cho `TextStyle`, nên thêm `style` sau này là cộng thêm (không phá). Đây là lý do gộp `#[non_exhaustive]` vào QĐ-10.

### QĐ-12 — Builder `TextStyle` theo quy ước `with_*` (E-TXT3+)

- **(A) Thêm `with_family`, `with_max_width` (cộng thêm); chuyển người gọi; rồi `#[deprecated]` `family()`/`wrapped()` ở PR phá; gỡ hẳn ở bản beta** — khuyến nghị, khớp quy ước G0 (ADR 0014 mục 6.2, 7.3).
  - `#[deprecated]` là cảnh báo, nhưng CI của engine, macon-ui và macon-studio dùng `-D warnings` ⇒ với họ đó là lỗi build. Vì vậy deprecate **sau** khi người gọi đã chuyển (khác [kế hoạch], nơi deprecate ngay ở PR cộng thêm đầu tiên): nếu deprecate sớm, job đêm `engine-compat` của macon-ui (build với engine `main` không ghim, ADR 0014 ràng buộc 8) sẽ đỏ tới khi macon-ui đổi tên — nếu job đó chạy clippy `-D warnings` (chưa kiểm trong repo này).
  - Người gọi đã biết (theo [kế hoạch]): macon-ui dùng `.family(` (`crates/macon-ui/src/layouts.rs:257-258` ở `a0965f3`); macon-studio dùng `.wrapped(` (`crates/studio/src/lib.rs:590,843` ở `dd8e0b8`); engine dùng `.family(`/`.wrapped(` ở 43 dòng trong 17 tệp `src/`, `tests/`, `examples/` (grep ở `1f6d193`).
- (B) Giữ tên `family()`/`wrapped()`, chỉ thêm `with_weight`/`with_style`. Rẻ hơn (không đổi tên ở ba repo), nhưng lệch quy ước `with_*` và để hai kiểu đặt tên trên cùng struct. Chủ dự án có thể chọn (B); khi đó bỏ bước T3b khỏi chuỗi mục 5, chỉ còn phá do `#[non_exhaustive]` ([kế hoạch] ghi không có literal `TextStyle`/`Span` ở macon-ui/macon-studio; thực tế macon-ui có một, xem mục 5).

### QĐ-13 — Bật/tắt IME (E-TXT5)

- `ctx.set_ime_allowed(bool)`: lệnh hoãn (`Commands` thêm `ime_allowed: Option<bool>`), lần gọi cuối thắng, chỉ gọi winit khi giá trị đổi; headless hợp lệ, không làm gì (như `set_ime_cursor_area`, `runtime/context.rs:132-133`).
- Mặc định khi mở cửa sổ: **giữ `true`** (như `platform/mod.rs:105`) để không đổi hành vi hiện có. Đổi về `false` (mặc định của winit) là đổi hành vi, chủ dự án quyết (mục 9, Q10).
- Hành vi khi tắt IME giữa preedit (có phát `ImeDisabled`, có commit dở không) là **chưa kiểm**, phải đo tay trên Windows (mục 6).

---

## 4. API đề xuất (chữ ký Rust) — **ĐỀ XUẤT, CHƯA FREEZE**

Đã có ở `1f6d193` (không đổi chữ ký): `TextSystem::{new, deterministic, with_font_data, load_font, font_by_name, set_generic, set_font_config, font_config, set_font_byte_budget, font_byte_budget, layout_text, measure}`, `Context::measure_text`, `Context::set_ime_cursor_area`, `TextStyle::{new, wrapped, family}`, `Span::{new, with_size, with_color}`, `FontFamily`, `FontConfig`, `FontId`, `PlatformEvent::{Key, PointerButton, FocusChanged, ImeEnabled, ImeDisabled, ImePreedit, TextInput}`, `headless::run`.

```rust
// ---- QĐ-1 (E-TXT1) — mới, cộng thêm ------------------------------------------
impl Context<'_> {
    pub fn layout_text(&mut self, text: &str, style: &TextStyle, spans: &[Span])
        -> Result<TextLayout, TextLayoutError>;
}

// ---- QĐ-3 (E-TXT2) — mới trên TextSystem, cộng thêm ----------------------------
impl TextSystem {
    /// Face hệ thống có tên họ `family_name` (so khớp chính xác); không tính ngân sách byte, có tính
    /// `MAX_FONTS`; gọi lại cùng tên trả cùng id; không tự gán generic. `None`: không có, hệ thống
    /// `deterministic()`, hoặc đã chạm `MAX_FONTS`.
    pub fn system_font(&mut self, family_name: &str) -> Option<FontId>;
    /// `Some(true)` nếu face của `id` khai đơn cách (bảng `post`); `None` nếu `id` lạ.
    pub fn is_monospace(&self, id: FontId) -> Option<bool>;
}

// ---- QĐ-2 + QĐ-3 (E-TXT2) — mới trên Context, uỷ quyền, có hiệu lực ngay --------
impl Context<'_> {
    pub fn load_font(&mut self, font_data: Vec<u8>) -> Result<FontId, Error>;
    pub fn font_by_name(&self, name: &str) -> Option<FontId>;
    pub fn system_font(&mut self, family_name: &str) -> Option<FontId>;
    pub fn is_monospace(&self, id: FontId) -> Option<bool>;
    pub fn set_generic(&mut self, family: FontFamily, font: FontId) -> Result<(), Error>;
    pub fn set_font_config(&mut self, config: FontConfig) -> Result<(), Error>;
}
// QĐ-4, QĐ-5: không đổi chữ ký; đổi hành vi của TextSystem::new() + load_font.

// ---- QĐ-6 (E-HEADLESS-INPUT) — mới, cộng thêm ----------------------------------
#[must_use]
pub struct HeadlessRunner { /* riêng tư */ }
impl HeadlessRunner {
    pub fn new(config: HeadlessConfig) -> Self;
    pub fn with_text_system(self, text: TextSystem) -> Self;
    pub fn run(self, app: impl App, on_frame: impl FnMut(&Image)) -> Result<(), Error>;
}
// headless::run(config, app, on_frame) giữ nguyên = HeadlessRunner::new(config).run(app, on_frame).

// ---- QĐ-8 (E-TXT4) — mới, cộng thêm --------------------------------------------
impl Context<'_> {
    /// Ghi sau khi `event` trả về (lệnh hoãn, lần cuối thắng; chỉ áp khi có focus).
    /// `Err(TooLarge)` ngay nếu vượt `MAX_CLIPBOARD_TEXT_BYTES`.
    pub fn set_clipboard_text(&mut self, text: impl Into<String>) -> Result<(), ClipboardError>;
    /// Xin đọc; kết quả đến bằng `PlatformEvent::ClipboardText` ngay sau sự kiện này.
    pub fn request_clipboard_text(&mut self);
}
// PlatformEvent (đã #[non_exhaustive]): + ClipboardText(Result<String, ClipboardError>)
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ClipboardError {
    Unavailable,              // không mở được clipboard hệ thống
    NotAllowed,               // đọc ngoài cử chỉ người dùng hoặc khi không có focus
    NotText,                  // clipboard không có văn bản (kể cả rỗng)
    TooLarge { len: usize },
    Os(String),               // thông điệp lỗi OS, KHÔNG chứa nội dung clipboard
}
pub const MAX_CLIPBOARD_TEXT_BYTES: usize = 16 * 1024 * 1024; // chủ dự án chốt
pub(crate) trait ClipboardBackend {
    fn get_text(&mut self) -> Result<String, ClipboardError>;
    fn set_text(&mut self, text: String) -> Result<(), ClipboardError>;
}

// ---- QĐ-10, QĐ-11, QĐ-12 (E-TXT3+) ---------------------------------------------
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FontWeight(u16);                       // kẹp 1..=1000
impl FontWeight {
    pub const THIN: Self; /* … */ pub const NORMAL: Self; pub const MEDIUM: Self;
    pub const SEMIBOLD: Self; pub const BOLD: Self; /* … */ pub const BLACK: Self;
    pub const fn new(value: u16) -> Self;
    pub const fn value(self) -> u16;
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum FontStyle { #[default] Normal, Italic, Oblique }   // QĐ-11

#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]                                  // MỚI ở PR-T3c (phá)
pub struct TextStyle {
    pub size: f32,
    pub family: FontFamily,
    pub max_width: Option<f32>,
    pub weight: FontWeight,                        // MỚI ở PR-T3c, mặc định NORMAL
    pub style: FontStyle,                          // MỚI ở PR-T3c (nếu QĐ-11 được duyệt)
}
impl TextStyle {
    pub const fn with_family(self, family: FontFamily) -> Self;   // PR-T3a
    pub const fn with_max_width(self, max_width: f32) -> Self;    // PR-T3a
    pub const fn with_weight(self, weight: FontWeight) -> Self;   // PR-T3c
    pub const fn with_style(self, style: FontStyle) -> Self;      // PR-T3c
    #[deprecated(note = "dùng with_family")]    pub const fn family(self, f: FontFamily) -> Self;  // PR-T3c
    #[deprecated(note = "dùng with_max_width")] pub const fn wrapped(self, w: f32) -> Self;         // PR-T3c
}
// Span: + #[non_exhaustive] ở PR-T3c; không thêm weight/style theo span.

// ---- QĐ-13 (E-TXT5) — mới, cộng thêm -------------------------------------------
impl Context<'_> { pub fn set_ime_allowed(&mut self, allowed: bool); }
```

Mọi kiểu mới công khai phải có `///` tiếng Việt (lint `missing_docs`) và cập nhật `docs/SDK.md`, `docs/CODEMAP.md` (sinh lại).

---

## 5. Phá API và kế hoạch di chuyển

### 5.1 Nguyên tắc (yêu cầu của chủ dự án)

1. **Bản cũ phải dùng được qua `rev`/`tag` ghim.** Mốc ghim không phá: tag `v0.1.0-alpha.1` (`218c7fc`, `docs/RELEASE_NOTES.md:3`) và rev `1f6d193` (đang được macon-ui ghim). Trước khi merge mỗi PR phá, `docs/RELEASE_NOTES.md` mục "Chưa phát hành" ghi **commit cuối cùng chưa phá** để người dùng ghim, ví dụ:
   ```toml
   # Cargo.toml của ứng dụng chưa muốn di chuyển
   macon-engine = { git = "<url repo engine>", rev = "<commit cuối chưa phá>" }
   ```
   Có tạo tag mốc trước PR phá hay không: chủ dự án quyết (mục 9, Q11).
2. **Chuỗi PR kiểu G0** (ADR 0014 mục 7.4): (1) engine **thêm mới**, không phá; (2) **chuyển người gọi** (engine nội bộ, macon-ui, macon-studio) qua bump `rev`; (3) engine **phá**; (4) macon-ui bump `rev`. Bước phá chỉ merge sau khi bước chuyển người gọi đã merge ở macon-ui.
3. Mỗi PR phá kèm: `compile_fail` doctest cho cách dùng cũ (mẫu `runtime/event.rs:14-20`), ghi chú di chuyển trong `docs/RELEASE_NOTES.md` (mã trước/sau), cập nhật `docs/SDK.md`.

### 5.2 Phần nào phá

| QĐ | Loại | Ai bị ảnh hưởng | Cách xử lý |
|---|---|---|---|
| QĐ-1, 2, 3, 6, 7, 8, 9, 13 | Cộng thêm | Không | Không cần di chuyển |
| QĐ-4 | Đổi hành vi `TextSystem::new()` + `load_font` lần đầu | Mã dựa vào việc font đầu chiếm generic trên hệ thống có font hệ thống; trong repo không có (mục 3, QĐ-4) | Ghi chú phát hành; gọi `set_generic` tường minh |
| QĐ-5 | Đổi hành vi generic trên Windows | App cửa sổ dùng `Monospace`/`Serif` trên Windows | Ghi chú phát hành; muốn giữ cũ thì `set_generic(…, system_font("Segoe UI")?)` |
| QĐ-10, 11 | **Phá**: literal/pattern đủ trường của `TextStyle`, `Span` (literal: E0639; pattern thiếu `..`: E0027/E0638) | Engine: 1 literal `Span` (`tests/text_layout.rs:200`); macon-ui: 1 literal `Span` (`crates/macon-ui/src/styles.rs`; [kế hoạch] ghi 0 là sai), sửa ở macon-ui#97, phải merge trước khi macon-ui bump `rev`; macon-studio: 0 literal (theo [kế hoạch], chưa kiểm) | Chuỗi 5.3 |
| QĐ-12 | **Phá dưới `-D warnings`**: `#[deprecated]` `family()`/`wrapped()` | Engine (17 tệp), macon-ui, macon-studio (mục 3, QĐ-12) | Chuỗi 5.3; deprecate sau khi người gọi đã chuyển |

### 5.3 Chuỗi PR của E-TXT3+

1. **PR-T3a (engine, cộng thêm):** thêm `FontWeight`, `FontStyle` (chưa nối vào `TextStyle`), `TextStyle::with_family`, `TextStyle::with_max_width`; chuyển mọi chỗ trong engine sang tên mới; đổi literal `Span` ở `tests/text_layout.rs:200` sang `Span::new(..).with_*`. **Không** deprecate. Không phá.
2. **PR-T3b (macon-ui; macon-studio cùng đợt):** bump `rev` lên PR-T3a; `.family(` → `.with_family(`, `.wrapped(` → `.with_max_width(`; không còn literal `TextStyle`/`Span`. Bỏ bước này nếu chủ dự án chọn QĐ-12 (B).
3. **PR-T3c (engine, phá):** `#[non_exhaustive]` cho `TextStyle`, `Span`; trường `weight`, `style`; `with_weight`, `with_style`; `#[deprecated]` cho `family()`/`wrapped()`; shaping, `LayoutKey`, `primary_font`; font thử nghiệm; golden. Trước khi merge: chạy `engine-compat` của macon-ui với nhánh PR-T3c (như ADR 0014 mục 7.5).
4. **PR-T3d (macon-ui, macon-term):** bump `rev` (dự kiến không đổi mã nếu T3b đã xong).
5. Gỡ `family()`/`wrapped()`: ở bản beta, ngoài chuỗi này.

Mã trước/sau (đưa vào ghi chú phát hành):

```rust
// Trước (vỡ ở PR-T3c)
let s = TextStyle { size: 14.0, family: FontFamily::Monospace, max_width: None };
let s2 = TextStyle::new(14.0).family(FontFamily::Monospace).wrapped(200.0); // cảnh báo deprecated
let sp = Span { range: 0..3, size: None, color: Some(c) };
// Sau
let s = TextStyle::new(14.0).with_family(FontFamily::Monospace)
    .with_weight(FontWeight::BOLD).with_style(FontStyle::Italic);
let s2 = TextStyle::new(14.0).with_family(FontFamily::Monospace).with_max_width(200.0);
let sp = Span::new(0..3).with_color(c);
```

macon-term chưa có mã: viết bằng `with_*` từ đầu.

---

## 6. Tiêu chí nghiệm thu

Mọi WP: lệnh CI của repo xanh (`cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo check --workspace --locked`; `cargo test --workspace --locked`; `python -m unittest discover -s tools -p "test_*.py"`; `python tools/check_boundaries.py`; `python tools/generate_codemap.py --check`), cập nhật `docs/SDK.md`, `docs/RELEASE_NOTES.md`, `docs/CODEMAP.md`. Test GPU chạy tuần tự (một tiến trình GPU tại một thời điểm).

| WP | Tiêu chí đo được |
|---|---|
| E-TXT1 | (1) `ctx.layout_text` = `TextSystem::layout_text` trên cùng hệ thống (size, `line_count`, `caret_rect` mọi grapheme); (2) `ctx.layout_text(t, s, &[])` rồi vẽ cùng chuỗi ở scale 1 ⇒ `stats().shapes` không tăng; (3) scale 1/1,25/1,5/2: \|`caret_rect(i).x * scale` − x glyph đặt\| ≤ 1 px vật lý cho chuỗi Việt + Latin (CPU, font trong `tests/fonts`); (4) macon-ui thêm test hợp đồng qua headless |
| E-TXT2 | (1) Hệ thống có font hệ thống: nạp icon font đầu tiên ⇒ `SansSerif` không đổi; hệ thống `deterministic()` ⇒ vẫn tự gán (QĐ-4); (2) `FontId` từ `ctx.load_font` vẽ được, `GlyphReport::fallback == 0` cho ký tự có trong font; (3) vượt ngân sách ⇒ `Error::Budget`, hệ thống không đổi; (4) `system_font` trên `deterministic()` ⇒ `None`; gọi hai lần ⇒ cùng id; `font_bytes` không tăng; (5) Windows (bỏ qua có in `SKIPPED` nếu thiếu font): `system_font("Consolas")` có, `is_monospace == Some(true)`, sau `set_generic(Monospace, id)` thì `measure("iiii") == measure("MMMM")`; (6) đơn cách tất định trên Linux CI bằng font thử nghiệm sinh bằng script (cùng kiểu `tests/fonts/synth_color_fonts.py`); (7) nếu QĐ-5: trên Windows, `TextSystem::new()` cho `Monospace` đơn cách mà không gọi `set_generic` |
| E-HEADLESS-INPUT (phần QĐ-6) | `HeadlessRunner::with_text_system(TextSystem::with_font_data(..))` ⇒ `ctx.measure_text` khớp `TextSystem` tất định, không phụ thuộc máy; `headless::run` giữ hành vi |
| E-TXT4 | (1) Headless: ghi rồi đọc trong cử chỉ ⇒ đúng byte (chuỗi Việt NFD); đọc khi rỗng ⇒ `NotText`; đọc trong `Timer` ⇒ `NotAllowed`; (2) unit: ghi lần cuối thắng; vượt 16 MiB ⇒ `TooLarge`; `Debug` lỗi không chứa nội dung (test chuỗi bí mật); (3) `compile_fail` cho `match` đủ biến thể `ClipboardError`; (4) `cargo deny check` xanh với quyết định QĐ-9; `cargo tree -p macon-engine -e normal -i image` không có `image`; (5) thủ công Windows 11: chép sang Notepad và ngược lại, chuỗi Việt tổ hợp giữ nguyên byte; dán 10 MiB không treo UI quá 1 s; ghi vào `docs/research/` |
| E-TXT3+ | (1) Nạp BeVietnamPro Regular + Bold (cùng dự án, SIL OFL 1.1, `tests/fonts/OFL.txt` đã có; cập nhật `tests/fonts/README.md`) ⇒ đậm rộng hơn thường; (2) `Strict` chấp nhận chữ đậm khi có face Bold; (3) đậm và thường không trùng mục cache (`shapes` tăng đúng 1); (4) nghiêng khi chỉ có Regular ⇒ glyph có cờ nghiêng giả (test nội bộ); (5) `compile_fail` E0639 cho literal `TextStyle` và `Span`; (6) golden GPU 4 dòng thường/đậm/nghiêng/đậm-nghiêng ở scale 1 và 2 với `TextSystem::deterministic()`, thêm đúng một dòng vào `GPU_TESTS` (`.github/workflows/ci.yml:60`), ảnh tạo bằng `MACON_UPDATE_GOLDEN` một lần và được xem trước khi commit; (7) macon-ui, macon-studio xanh sau T3b/T3d |
| E-TXT5 | (1) Tự động (CPU): lệnh ghi đúng, lần cuối thắng, không gọi thì không đổi; headless gọi được; (2) thủ công Windows 11 (bộ gõ Telex): `allowed=false` gõ `aa` ra `Key` + `TextInput("a")` ×2, không `ImePreedit`; `allowed=true` ra preedit rồi đúng một `TextInput("â")`; tắt giữa preedit: ghi hành vi thật, không commit trùng; ở scale 1,5 cửa sổ gợi ý nằm cạnh caret khi dùng `caret_rect` từ `Context::layout_text` |

---

## 7. Ánh xạ ADR → WP và thứ tự

| WP | QĐ | Phá? | Phụ thuộc | Ghi chú |
|---|---|---|---|---|
| E-TXT1 | QĐ-1 | Không | — | Uỷ quyền một dòng; có thể gộp vào PR E-TXT2 để `runtime/context.rs` chỉ sửa một lần. Bắt buộc trước U8 của macon-ui |
| E-TXT2 | QĐ-2, 3, 4, 5, 7 | Đổi hành vi | — | Impl có thể làm trước; **merge chờ ADR này được duyệt** ít nhất QĐ-2, QĐ-3, QĐ-4 (QĐ-5 tách được) |
| E-HEADLESS-INPUT | QĐ-6 | Không | — | Phần `with_text_system` chỉ khi QĐ-6 được duyệt |
| E-PERF-TXT | (không có QĐ; nội bộ) | Không | — | Sửa `text/cache.rs`, `text/layout.rs`; **merge trước E-TXT3+** vì cùng tệp |
| E-TXT4 | QĐ-8, 9 | Không | E-HEADLESS-INPUT (test tích hợp), E-WIN (cùng sửa `Commands`/`dispatch`); **QĐ-9 do chủ dự án chốt** | Tệp: `runtime/context.rs`, `runtime/loop_state.rs`, `runtime/event.rs`, `platform/mod.rs`, `headless.rs`, `Cargo.toml`, `Cargo.lock`, `deny.toml` |
| E-TXT3+ (T3a → T3b → T3c → T3d) | QĐ-10, 11, 12 | **Có** (T3c) | E-TXT2 (`text/font.rs`; `system_font` cho test Consolas đậm), E-PERF-TXT | QĐ-11 cần đồng ý riêng |
| E-TXT5 | QĐ-13 | Không | — | Độc lập; nên trước U8 |

**Thứ tự merge đề xuất** (khớp [kế hoạch], thêm E-TXT1 và E-TXT5): E-HEADLESS-INPUT → E-TXT1 + E-TXT2 (khi ADR được duyệt) → E-PERF-TXT → E-TXT4 (khi QĐ-9 chốt) → PR-T3a → T3b (macon-ui, macon-studio) → PR-T3c → T3d. E-TXT5 xen vào bất kỳ lúc nào trước U8. Các WP không thuộc ADR này (E-KEY, E-WIN) theo [kế hoạch].

---

## 8. Hệ quả

### 8.1 Thay đổi API công khai
- Thêm: các phương thức `Context` ở mục 4; `TextSystem::system_font`, `is_monospace`; `HeadlessRunner`; `ClipboardError`, `MAX_CLIPBOARD_TEXT_BYTES`, `PlatformEvent::ClipboardText`; `FontWeight`, `FontStyle`; `TextStyle::with_*`; `Context::set_ime_allowed`.
- Phá (một lần, PR-T3c): `#[non_exhaustive]` cho `TextStyle`, `Span`; trường mới; `family()`/`wrapped()` deprecated.
- Đổi hành vi: QĐ-4; QĐ-5 nếu duyệt.
- Phụ thuộc mới: `arboard` (nếu QĐ-9 (A)); ngoại lệ giấy phép trong `deny.toml`.

### 8.2 Rủi ro
- **R-1** `system_font` chọn sai face hoặc không khớp tên (tên họ bản địa hoá, họ có nhiều tệp): chưa thử. Giảm: test Consolas trên Windows; app kiểm `is_monospace` và đo.
- **R-2** QĐ-5 đổi hình ảnh app cửa sổ trên Windows; chưa có golden cửa sổ để so.
- **R-3** Đậm thiếu face ⇒ âm thầm vẽ thường (không có đậm giả, không có bộ đếm). Giảm: ghi SDK; Q9.
- **R-4** Deprecate làm đỏ CI phía dưới (`-D warnings`). Giảm: deprecate ở PR-T3c, sau T3b.
- **R-5** `arboard` trên X11 giữ selection bằng luồng nền và mất nội dung khi thoát nếu không có clipboard manager; Wayland thuần không có `wayland-data-control`: theo hiểu biết, **chưa đọc nguồn, chưa thử**. Windows: `OpenClipboard` thất bại khi tiến trình khác giữ clipboard — `arboard` có thử lại không: chưa đọc nguồn.
- **R-6** Đọc clipboard chạy đồng bộ trên luồng vòng lặp ở E-TXT4 (mục QĐ-8): clipboard lớn hoặc tiến trình giữ selection chậm có thể làm giật một khung.
- **R-7** Cổng cử chỉ có thể quá chặt cho UI (vd. menu ngữ cảnh mở bằng phím rồi chọn bằng `Enter` vẫn là `Key`, ổn; nhưng lệnh dán phát từ hẹn giờ/hoạt ảnh thì bị từ chối). Cần macon-ui xác nhận.
- **R-8** `layout_text` gọi nhiều đẩy bố cục của bộ vẽ ra khỏi bộ nhớ đệm 64 mục; ở HiDPI một chuỗi chiếm hai mục (dp + px). E-PERF-TXT xử lý.
- **R-9** Ngoại lệ BSL-1.0 mở tiền lệ ngoại lệ theo crate; cần ghi lý do trong PR theo `deny.toml:8`.

### 8.3 Giới hạn không đóng được trong ADR này
- Không có đậm giả (cosmic-text 0.19 không hỗ trợ).
- Headless/cửa sổ dùng font hệ thống thì không tất định giữa máy; chỉ `deterministic()` + font nạp tường minh là tất định.
- Clipboard: không ảnh/HTML/primary selection; nội dung X11 có thể mất khi app thoát; không đọc bất đồng bộ thật ở E-TXT4.
- IME: không `ImePurpose` trên Windows/X11/macOS (winit 0.30); không huỷ composition tường minh; headless không có IME.
- Không test IME/clipboard hệ thống đầu-cuối trên CI; chỉ thủ công.
- Caret/vùng chọn không nghiêng theo nghiêng giả.

---

## 9. Quyết định của chủ dự án (2026-12-13)

### 9.1 Kết quả

Chủ dự án duyệt toàn bộ ADR này, kể cả quyết định giấy phép clipboard (QĐ-9) và chữ nghiêng (QĐ-11), theo các khuyến nghị đã ghi ở mục 3. Cụ thể từng câu hỏi dưới đây. Ở các dòng đánh dấu *(PM diễn giải)*, câu hỏi để mở mà chủ dự án không nêu riêng; PM ghi lại cách hiểu "duyệt hết = theo khuyến nghị của ADR" để người đọc kiểm tra và có thể đảo.

| Câu hỏi | Quyết định |
|---|---|
| Q1 QĐ-1..QĐ-4 (gồm đổi hành vi QĐ-4) | Duyệt. E-TXT2 được phép merge. |
| Q2 QĐ-5 generic theo font có thật trên Windows | Có *(PM diễn giải)*. |
| Q3 Phạm vi clipboard | Duyệt QĐ-8 và làm ngay (macon-term cần), không chờ Beta *(PM diễn giải)*. |
| Q4 QĐ-9 giấy phép | **(A)** `arboard` + ngoại lệ BSL-1.0 CHỈ cho `clipboard-win` và `error-code` trong `deny.toml` (không thêm BSL-1.0 vào `allow` chung). `wayland-data-control` KHÔNG bật *(PM diễn giải: không bật nên không cần kiểm giấy phép `wl-clipboard-rs`)*. |
| Q5 Giới hạn clipboard | `MAX_CLIPBOARD_TEXT_BYTES` = 16 MiB; lỗi ghi của OS không báo ở E-TXT4 *(PM diễn giải: theo đề xuất)*. |
| Q6 `system_font` | Trả `Option`. |
| Q7 QĐ-10 và chuỗi di chuyển 5.3 | Duyệt (phá một lần ở PR-T3c, theo kế hoạch di chuyển). |
| Q8 QĐ-11 nghiêng | Đồng ý mở rộng phạm vi. |
| Q9 `GlyphReport`/`TextStats` vào G0 | Có, gộp vào PR-T3c *(PM diễn giải)*. |
| Q10 QĐ-12 và QĐ-13 | (A) đổi tên `with_*` (tên cũ `#[deprecated]`); IME mặc định giữ `true` *(PM diễn giải)*. |
| Q11 Tag mốc trước PR-T3c | Chưa tạo. Tạo tag cần lời riêng của chủ dự án; PM chỉ ghi commit trong ghi chú phát hành *(PM diễn giải)*. |
| Q12 `HeadlessRunner::with_text_system` | Có *(PM diễn giải)*. |
| Q13 Số hiệu 0016 | Giữ 0016. |

### 9.2 Việc tiếp theo

Thứ tự merge theo mục 7. Mỗi WP vẫn qua cổng chuẩn (CI, QC, Codex); thay đổi `deny.toml` của E-TXT4 chỉ gồm hai ngoại lệ ở Q4, kèm lý do theo `deny.toml:8`.

### 9.3 Các câu hỏi gốc (lưu để tra cứu)


1. **Q1** Duyệt QĐ-1, QĐ-2, QĐ-3, QĐ-4 (điều kiện merge E-TXT2), gồm đổi hành vi QĐ-4.
2. **Q2** QĐ-5: generic theo font có thật trên Windows — có/không.
3. **Q3** Phạm vi clipboard (E-TXT4): trước Beta hay sau Beta; duyệt QĐ-8 (yêu cầu → sự kiện; cổng cử chỉ + focus; ghi chỉ khi có focus; headless rỗng trả `NotText`).
4. **Q4** **QĐ-9 giấy phép**: (A) `arboard` + ngoại lệ BSL-1.0 cho `clipboard-win` và `error-code` (khuyến nghị), (B) hạ `forbid` → `deny` và tự cài, hay (C) không làm ở engine. Có bật `wayland-data-control` không (khi đó phải kiểm giấy phép `wl-clipboard-rs`).
5. **Q5** Giới hạn `MAX_CLIPBOARD_TEXT_BYTES` (đề xuất 16 MiB); lỗi ghi clipboard của OS (sau khi lệnh hoãn được áp) báo thế nào — đề xuất E-TXT4 không báo, mở sự kiện riêng sau nếu cần.
6. **Q6** `system_font` trả `Option` hay `Result` (QĐ-3; khuyến nghị `Option`).
7. **Q7** QĐ-10 + chuỗi di chuyển mục 5.3 (phá một lần ở PR-T3c).
8. **Q8** **QĐ-11 nghiêng**: đồng ý mở rộng phạm vi hay không.
9. **Q9** Có đưa `GlyphReport`, `TextStats` vào G0 (`#[non_exhaustive]` + constructor) để sau này thêm bộ đếm "weight bị thay" mà không phá — đề xuất: có, gộp vào PR-T3c.
10. **Q10** QĐ-12 (A) đổi tên `with_*` hay (B) giữ tên cũ; QĐ-13 mặc định IME giữ `true` hay đổi `false`.
11. **Q11** Có tạo tag mốc (vd. trước PR-T3c) để người dùng ghim, hay chỉ ghi commit trong ghi chú phát hành.
12. **Q12** QĐ-6: `HeadlessRunner::with_text_system` — có/không.
13. **Q13** (PM) Số hiệu: ADR này dùng 0016 trong khi 0015 (G3) chưa có văn bản; xác nhận cách đánh số (xem `docs/adr/README.md`).

## 10. Sửa đổi 2026-12-24 — canh lề và hướng đoạn [Chấp nhận 2026-12-25]

**Trạng thái: Chấp nhận (chủ dự án duyệt 2026-12-25).** QĐ-14 đã có mã (2026-12-25); QĐ-15 chưa, còn chờ cosmic-text. Hình dạng hai API đã được một lượt soát độc lập chốt (issue #396, `changes/ISSUE-396.md` trong PR #404); đó không phải lời duyệt của chủ dự án. Mã đối chiếu: `46224794` của `main`; cosmic-text 0.19.0 đọc từ mã nguồn, chưa chạy thử.

**Trái quyết định cũ.** Mục 2 từng xếp "căn lề" và "hướng BiDi tường minh" vào phi mục tiêu. Sửa đổi này bỏ hai mục đó, vì:
- Canh giữa và canh phải là nhu cầu thường gặp của UI. Ứng dụng tự dời `origin` thì chỉ đúng với chữ một dòng; chữ nhiều dòng phải tự tách và đo từng dòng.
- cosmic-text đã canh được từng dòng (`BufferLine::set_align`), không cần đổi atlas hay rasterize.
- `TextStyle` đã `#[non_exhaustive]` (QĐ-10), nên thêm trường không phá API.
- Hướng tự dò sai với đoạn RTL mở đầu bằng chữ Latin. Mục này vẫn phải chờ cosmic-text (QĐ-15).

### QĐ-14 — Canh lề: `TextAlign` (làm trước)

```rust
// Đã làm, nhãn Experimental
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum TextAlign { #[default] Start, Left, Center, Right, End }

impl TextStyle {
    #[must_use]
    pub const fn with_align(self, align: TextAlign) -> Self;
}
```

Giá trị nằm ở trường mới `TextStyle::align`, `pub` như các trường hiện có. Canh lề áp cho cả đoạn chữ, không theo span.

| Giá trị | Dòng LTR | Dòng RTL | `cosmic_text::Align` |
|---|---|---|---|
| `Start` (mặc định) | trái | phải | `None`, như hiện nay |
| `Left` | trái | trái | `Left` |
| `Center` | giữa | giữa | `Center` |
| `Right` | phải | phải | `Right` |
| `End` | phải | trái | `End` |

- `Left`/`Right` theo mép vật lý. `Start`/`End` theo hướng của dòng cứng chứa nó; các dòng mềm trong một dòng cứng cùng hướng.
- **Bề rộng để canh:** có `max_width` hợp lệ thì canh trong `max_width` (kể cả phần nới 1/16384 của `wrap_limit`). Không có thì canh theo dòng dài nhất của cả đoạn.
- cosmic-text không tự làm được vế sau: thiếu bề rộng, nó canh mỗi dòng cứng theo dòng dài nhất của riêng dòng cứng đó. Engine phải dàn lại vị trí với bề rộng chung. PR #404 làm việc này cho RTL (`rtl_box_width`); QĐ-14 mở rộng điều kiện cho mọi giá trị canh lề (nay là `align_box_width`).
- Dòng rộng hơn giới hạn không bị đẩy ra ngoài thêm: dòng LTR bám mép trái, dòng RTL bám mép phải, ở mọi giá trị.

**Ảnh hưởng:**

| Phần | Kết quả |
|---|---|
| `measure`, `TextLayout::size` | Không đổi: bề rộng vẫn là dòng dài nhất, ngắt dòng và chiều cao như cũ. Có `max_width` thì chữ có thể nằm ngoài khoảng `0..size().width`, như chữ RTL hiện nay; người gọi chừa chỗ theo `max_width`. |
| Con trỏ, `hit_test`, vùng chọn | Dòng có glyph: tự đúng, vì toạ độ lấy từ glyph đã dàn. **Dòng trống: phải thêm mã.** `RunIndex::x_at` trả 0 khi dòng không có glyph; con trỏ phải nằm ở mép canh (`Right`: mép phải, `Center`: giữa). |
| Dòng trống với `Start`/`End` | Không có ký tự để dò hướng nên là LTR: `Start` ở mép trái (như hiện nay), `End` ở mép phải. |
| Bộ nhớ đệm bố cục | `align` phải vào `LayoutKey`, `Entry`, `hash_all` và `Entry::matches`. Thiếu ở phép so sánh thì trả nhầm bố cục của giá trị khác. Đổi canh lề là một mục mới và một lần shaping. |
| Biên chữ của lớp (`gpu/layer_bounds.rs`) | Trên `main`, `text_bounds` lấy `ox..ox + size.width` nới 1 em, không phủ chữ canh giữa/phải trong `max_width`. PR #404 đổi sang mép thật của glyph. **PR #404 đã merge; điều kiện trước QĐ-14 đã đủ.** |

**Hành vi mặc định không đổi:** `Start` truyền `None` xuống cosmic-text, nên bố cục và ảnh golden của mã không gọi `with_align` giữ nguyên. Việc PR #404 dời dòng RTL ngắn khi không có `max_width` là sửa lỗi riêng, không thuộc sửa đổi này.

**Test bắt buộc:**
1. Năm giá trị × dòng LTR/RTL × có/không `max_width`: mép glyph đúng bảng trên, gồm nhiều dòng cứng dài ngắn khác nhau và ngắt dòng mềm.
2. `Start` cho đúng vị trí glyph như khi không gọi `with_align`; golden hiện có không đổi.
3. `size` và số dòng bằng nhau giữa năm giá trị.
4. Con trỏ, `hit_test`, vùng chọn ở mỗi giá trị, gồm dòng trống đầu/giữa/cuối và chuỗi rỗng, có và không có `max_width`.
5. Hai kiểu chỉ khác `align` không dùng chung mục cache; thêm `align` vào test khoá trong `text/cache_tests.rs`.
6. Biên lớp phủ hết mực của chữ canh giữa và phải trong `max_width`, ở nhiều scale.
7. Một test pixel cho chữ canh giữa và phải; `measure` và vẽ khớp nhau ở scale khác 1.
8. Dòng rộng hơn `max_width`, và khoảng trắng cuối dòng (đã kiểm: dấu cách cuối dòng cứng có tính, như `measure`; dấu cách ở chỗ xuống dòng mềm không tính, dấu cách thêm ở đó tính khi còn vừa khung; đã ghi vào tài liệu của `TextAlign`).

### QĐ-15 — Hướng đoạn: `TextDirection` (làm sau)

```rust
// ĐỀ XUẤT, chưa làm được với cosmic-text 0.19
#[non_exhaustive]
pub enum TextDirection { #[default] Auto, Ltr, Rtl }
impl TextStyle { pub const fn with_direction(self, direction: TextDirection) -> Self; }
```

- **Điều kiện bắt đầu:** cosmic-text nhận mức đoạn từ ngoài. Bản 0.19.0 gọi `BidiInfo::new(line, None)` (`src/shape.rs:1348`). Hướng đi là gửi bản vá lên cosmic-text. Không thêm API trước, vì `Ltr`/`Rtl` khi đó không có tác dụng.
- `Auto` giữ cách dò hiện nay: ký tự có hướng đầu tiên, riêng từng dòng cứng.
- Khi có, hướng đặt tường minh quyết định `Start`/`End`, kể cả ở dòng trống, và cũng phải vào khoá bộ nhớ đệm. Nó đổi thứ tự hiển thị, nên phải kiểm lại con trỏ và vùng chọn với chữ lẫn hai hướng.
- **Không chèn LRM/RLM** vào chuỗi: ký tự thêm vào làm lệch chỉ số byte của con trỏ, vùng chọn và span.

### 10.1 Phương án đã bỏ

- **Ứng dụng tự dời `origin`:** xem lý do ở đầu mục 10.
- **Chỉ `Left`/`Center`/`Right`:** không diễn đạt được "theo hướng đọc", và mặc định `Left` sẽ đổi hành vi của chữ RTL.
- **Lộ `cosmic_text::Align`:** đưa kiểu của crate ngoài vào API công khai.
- **Canh đều hai bên (`Justified`):** chưa có nhu cầu, và nó đổi khoảng cách từ cùng `line_w`. `#[non_exhaustive]` cho phép thêm sau.
- **`size().width` bằng `max_width` khi có canh lề:** đổi nghĩa của `measure`, và làm số đo phụ thuộc canh lề.
- **Làm hai API cùng lúc:** giữ `TextAlign` lại để chờ cosmic-text.

### 10.2 Chủ dự án cần quyết

1. **Q14** Duyệt QĐ-14, gồm việc bỏ "căn lề" khỏi phi mục tiêu.
2. **Q15** Duyệt hướng của QĐ-15 (chờ cosmic-text, không chèn LRM/RLM), gồm việc bỏ "hướng BiDi tường minh" khỏi phi mục tiêu.

## Chưa kiểm chứng
- Độ lệch caret (dàn ở dp) so với glyph vẽ (dàn ở px vật lý) ở HiDPI.
- fontdb chọn đúng face đậm/nghiêng khi một họ có nhiều tệp (Consolas, BeVietnamPro hai tệp); `FaceInfo::monospaced` của Cascadia Mono/Consolas.
- Font hệ thống trên runner Linux CI có face đậm/nghiêng không.
- Cú pháp `exceptions` của cargo-deny ở bản cục bộ và bản CI; `arboard` 3.7 với `default-features = false` trên Windows kéo bản `windows-sys` nào.
- Hành vi `arboard` trên X11/Wayland/Windows khi clipboard bị giữ.
- Hành vi tắt IME giữa preedit trên Windows/X11.
- Job `engine-compat` của macon-ui có chạy clippy `-D warnings` không.
- Số liệu về macon-ui/macon-studio (người gọi `.family(`/`.wrapped(`, số literal) lấy từ [kế hoạch], không kiểm lại trong repo này.

## Lịch sử
- 2026-12-12: Đề xuất, nâng từ [nháp] (soạn trên `18ffc30`, số dòng đã cập nhật theo `1f6d193`) và bổ sung từ [kế hoạch]: `system_font`/`is_monospace` (QĐ-3), generic theo nền tảng (QĐ-5), nghiêng (QĐ-11), phương án giấy phép clipboard (QĐ-9), đặt deprecate sau bước chuyển người gọi (QĐ-12), headless rỗng trả `NotText` và `set_clipboard_text` trả `Result` cho `TooLarge` (QĐ-8).
- 2026-12-23: Làm QĐ-10 và QĐ-11 (issue #294, PR-T3c), nhãn Experimental. Khác bản duyệt: (1) có thêm độ đậm và kiểu nghiêng theo span, vì issue #294 đòi; (2) `family()`/`wrapped()` CHƯA `#[deprecated]` (bước T3b ở macon-ui chưa xác nhận); (3) không truyền thẳng độ đậm đã xin xuống cosmic-text mà tìm face gần nhất trong họ trước, vì cosmic-text 0.19 bỏ qua cả họ khi không face nào có đúng độ đậm đó; (4) `NORMAL`/`Normal` nghĩa là giữ face mà `FontFamily` đã chọn; (5) chưa có golden GPU riêng cho đậm/nghiêng, thay bằng test pixel ở `tests/text_spans_render.rs`.
- 2026-12-23: Làm Q9: `GlyphReport` và `TextStats` là `#[non_exhaustive]`. Hàm dựng là `Default` có sẵn, không thêm `new`. Mục 1.3 và QĐ-10 mô tả trạng thái trước đó. Chưa thêm bộ đếm "weight bị thay". Trong repo có một literal ngoài crate (`tests/font_resolution.rs`), đã sửa.
- 2026-12-24: Đề xuất sửa đổi mục 10 (issue #396): `TextAlign` (QĐ-14), `TextDirection` (QĐ-15); bỏ hai mục tương ứng khỏi phi mục tiêu. Chủ dự án duyệt 2026-12-25.
- 2026-12-25: Làm QĐ-14 đúng chữ ký đã duyệt, nhãn Experimental. Test: `tests/text_align.rs`, `tests/text_spans_render.rs` (pixel), test khoá, tỷ lệ lẻ, biên lớp và damage trong crate. QĐ-15 chưa làm: cosmic-text trong `Cargo.lock` vẫn là 0.19.0, `BidiInfo::new(line, None)`.
