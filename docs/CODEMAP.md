# CODEMAP: macon-engine

<!-- Sinh tự động bởi `tools/generate_codemap.py`: KHÔNG sửa tay. Sinh lại: `python tools/generate_codemap.py`; CI chạy `--check` và đỏ nếu tệp này lệch mã. -->

Macon Engine: nền tảng runtime và đồ họa dùng chung.

Nguồn: `crates/macon-engine/src` và `crates/macon-engine/tests` (không gồm `target/` hay dependency ngoài). Phụ thuộc lấy từ `crate::x` viết tường minh (bỏ `#[cfg(test)]`); API chỉ liệt kê mục `pub` cấp tệp gốc của module (module nội bộ: cả `pub(crate)`) và tên `pub use`, không gồm phương thức trong `impl`.

## Mục lục

- [`display_list`](#display_list): `pub mod`
- [`error`](#error): `pub mod`
- [`frame`](#frame): `mod` (nội bộ)
- [`geometry`](#geometry): `pub mod`
- [`gpu_timer`](#gpu_timer): `mod` (nội bộ)
- [`graphics`](#graphics): `pub mod`
- [`headless`](#headless): `pub mod`
- [`input`](#input): `pub mod`
- [`offscreen`](#offscreen): `pub mod`
- [`platform`](#platform): `pub mod`
- [`render`](#render): `mod` (nội bộ)
- [`resource`](#resource): `mod` (nội bộ)
- [`scheduler`](#scheduler): `pub mod`
- [`text`](#text): `pub mod`
- [`text_index`](#text_index): `pub mod`
- [`text_render`](#text_render): `mod` (nội bộ)
- [`time`](#time): `pub mod`
- [`viewport`](#viewport): `mod` (nội bộ)

## Thiếu tài liệu module

Không có: mọi module và tệp con đều có `//!`.

## display_list

- Hiển thị: `pub mod`
- Trách nhiệm: Display list: dữ liệu thuần mô tả những gì cần vẽ, theo đơn vị logic (dp).
- Tệp: `src/display_list.rs`
- Điểm vào (mục `pub` cấp tệp gốc): struct `Border`, `ClipGroup`, `DisplayList`, `RectPrimitive`, `TextPrimitive`, `ViewportPrimitive`; enum `ClipShape`, `Primitive`; const `MAX_CLIP_DEPTH`
- Phụ thuộc: `error`, `geometry`, `text`
- Được dùng bởi: `offscreen`, `platform`, `render`, `text_render`
- Test đơn vị trong module (`#[test]`): 10
- Test tích hợp (`tests/`):
  - `budget.rs` (theo import; 10 test)
  - `budget_final.rs` (theo import; 4 test)
  - `budget_peak.rs` (theo import; 1 test)
  - `budget_slots.rs` (theo import; 1 test)
  - `budget_total.rs` (theo import; 3 test)
  - `clip.rs` (theo import; 8 test)
  - `hardening_repro.rs` (theo import; 16 test)
  - `hardening_repro2.rs` (theo import; 10 test)
  - `headless.rs` (theo import; 3 test)
  - `lifecycle.rs` (theo import; 4 test)
  - `limits.rs` (theo import; 6 test)
  - `offscreen.rs` (theo import; 26 test)
  - `qa_p5_budget.rs` (theo import; 4 test)
  - `resource_snapshot.rs` (theo import; 2 test)
  - `text_layout.rs` (theo import; 12 test)
  - `text_spans_render.rs` (theo import; 1 test)
  - `viewport_text.rs` (theo import; 4 test)

## error

- Hiển thị: `pub mod`
- Trách nhiệm: Lỗi của engine. Không để lộ kiểu của `winit` hay `wgpu`.
- Tệp: `src/error.rs`
- Điểm vào (mục `pub` cấp tệp gốc): enum `Error`
- Re-export ở lib.rs: `Error`
- Phụ thuộc: (không module nào trong crate)
- Được dùng bởi: `display_list`, `frame`, `graphics`, `headless`, `offscreen`, `platform`, `render`, `scheduler`, `text`
- Test đơn vị trong module (`#[test]`): 1
- Test tích hợp (`tests/`):
  - `budget.rs` (theo import; 10 test)
  - `budget_final.rs` (theo import; 4 test)
  - `budget_peak.rs` (theo import; 1 test)
  - `budget_total.rs` (theo import; 3 test)
  - `font_resolution.rs` (theo import; 24 test)
  - `hardening_repro.rs` (theo import; 16 test)
  - `headless.rs` (theo import; 3 test)
  - `image_decode.rs` (theo import; 14 test)
  - `limits.rs` (theo import; 6 test)
  - `offscreen.rs` (theo import; 26 test)
  - `qa_p5_budget.rs` (theo import; 4 test)
  - `resource_snapshot.rs` (theo import; 2 test)
  - `viewport_text.rs` (theo import; 4 test)

## frame

- Hiển thị: `mod` (nội bộ)
- Trách nhiệm: Kết quả của MỘT khung vẽ, thống nhất cho đường cửa sổ và đường offscreen. Chỉ chứa phép ánh xạ thuần (không gọi GPU) để test trực tiếp; nơi vẽ ở `render.rs` và `offscreen.rs`.
- Tệp: `src/frame.rs`
- Điểm vào (mục `pub` cấp tệp gốc): enum `FrameOutcome`, `RetryReason`; fn `drawn_outcome`, `offscreen_result`, `surface_failure_outcome`
- Phụ thuộc: `error`, `render`
- Được dùng bởi: `offscreen`, `render`
- Test đơn vị trong module (`#[test]`): 6
- Test tích hợp (`tests/`): (không có tệp ghép theo tên hay import)

## geometry

- Hiển thị: `pub mod`
- Trách nhiệm: Kiểu hình học theo đơn vị logic (dp).
- Tệp: `src/geometry.rs`
- Điểm vào (mục `pub` cấp tệp gốc): struct `Color`, `Point`, `Rect`, `Size`
- Phụ thuộc: (không module nào trong crate)
- Được dùng bởi: `display_list`, `graphics`, `headless`, `input`, `offscreen`, `platform`, `render`, `text`
- Test đơn vị trong module (`#[test]`): 2
- Test tích hợp (`tests/`):
  - `budget.rs` (theo import; 10 test)
  - `budget_final.rs` (theo import; 4 test)
  - `budget_peak.rs` (theo import; 1 test)
  - `budget_slots.rs` (theo import; 1 test)
  - `budget_total.rs` (theo import; 3 test)
  - `clip.rs` (theo import; 8 test)
  - `font_resolution.rs` (theo import; 24 test)
  - `hardening_repro.rs` (theo import; 16 test)
  - `hardening_repro2.rs` (theo import; 10 test)
  - `headless.rs` (theo import; 3 test)
  - `lifecycle.rs` (theo import; 4 test)
  - `limits.rs` (theo import; 6 test)
  - `offscreen.rs` (theo import; 26 test)
  - `qa_p5_budget.rs` (theo import; 4 test)
  - `resource_snapshot.rs` (theo import; 2 test)
  - `text_bidi.rs` (theo import; 12 test)
  - `text_caret.rs` (theo import; 15 test)
  - `text_layout.rs` (theo import; 12 test)
  - `text_scripts.rs` (theo import; 7 test)
  - `text_spans_render.rs` (theo import; 1 test)
  - `viewport_text.rs` (theo import; 4 test)

## gpu_timer

- Hiển thị: `mod` (nội bộ)
- Trách nhiệm: Đo thời gian GPU của các lớp vẽ bằng timestamp query. Chỉ để benchmark: mặc định tắt, và chỉ có khi adapter hỗ trợ `TIMESTAMP_QUERY`. Bật thì mỗi lớp vẽ phải chờ GPU xong (đồng bộ) nên làm chậm khung; đừng bật trong ứng dụng thật.
- Tệp: `src/gpu_timer.rs`
- Điểm vào (mục `pub` cấp tệp gốc): struct `GpuTimer`
- Phụ thuộc: (không module nào trong crate)
- Được dùng bởi: `render`
- Test đơn vị trong module (`#[test]`): 0
- Test tích hợp (`tests/`): (không có tệp ghép theo tên hay import)

## graphics

- Hiển thị: `pub mod`
- Trách nhiệm: Graphics 2D (E5): logic vẽ riêng từng tính năng, tách khỏi `render.rs`.
- Tệp:
  - `src/graphics/clip.rs`: Vùng clip theo pixel vật lý cho scissor (E5.1).
  - `src/graphics/golden_cpu.rs`: Ảnh tham chiếu sinh bằng CPU cho gradient và path (chỉ test). Tất định, không cần GPU, chạy ở mọi job CI. Ảnh nằm trong `tests/golden/cpu/` và là đích so sánh (dung sai 3/255 mỗi kênh, như golden hiện có) cho bộ vẽ GPU khi phần GPU của E5.4/E5.6 xong; hiện test này chỉ khoá bộ nội suy gradient và bộ tessellation path khỏi thay đổi ngoài ý muốn (dung sai CPU với CPU là 1/255 cho khác biệt `powf` giữa nền tảng).
  - `src/graphics/gradient.rs`: Gradient (E5.6), phần thuần CPU: kiểu, kiểm tra dữ liệu và bộ nội suy chuẩn trên CPU.
  - `src/graphics/image.rs`: Ảnh làm nguồn vẽ (E5.3), phần thuần CPU: giải mã PNG có giới hạn và tay cầm có generation.
  - `src/graphics/mod.rs`: (gốc module, mô tả ở trên)
  - `src/graphics/path.rs`: Path 2D (E5.4), phần thuần CPU: dựng path có kiểm tra và tessellation bằng `lyon_tessellation`.
- Điểm vào (mục `pub` cấp tệp gốc): mod `gradient`, `image`, `path`
- Phụ thuộc: `error`, `geometry`
- Được dùng bởi: `render`
- Test đơn vị trong module (`#[test]`): 51
- Test tích hợp (`tests/`):
  - `image_decode.rs` (theo import; 14 test)

## headless

- Hiển thị: `pub mod`
- Trách nhiệm: Chạy một `App` không cửa sổ: cùng trait `App`, cùng `Context`, cùng `LoopState`/hẹn giờ/`Proxy` với đường cửa sổ. Dùng cho test animation, screenshot và CI không có màn hình.
- Tệp: `src/headless.rs`
- Điểm vào (mục `pub` cấp tệp gốc): struct `HeadlessConfig`; enum `TimeMode`; fn `run`; const `DEFAULT_MAX_EVENTS`
- Phụ thuộc: `error`, `geometry`, `offscreen`, `platform`, `scheduler`, `text`, `time`
- Được dùng bởi: (không module nào trong crate)
- Test đơn vị trong module (`#[test]`): 13
- Test tích hợp (`tests/`):
  - `headless.rs` (theo tên; 3 test)

## input

- Hiển thị: `pub mod`
- Trách nhiệm: Input thô theo kiểu của Macon (không lộ `winit`). Vị trí và delta cuộn tính bằng dp.
- Tệp: `src/input.rs`
- Điểm vào (mục `pub` cấp tệp gốc): struct `Modifiers`; enum `ButtonState`, `CursorIcon`, `Key`, `NamedKey`, `PointerButton`, `ScrollDelta`
- Phụ thuộc: `geometry`
- Được dùng bởi: `platform`
- Test đơn vị trong module (`#[test]`): 10
- Test tích hợp (`tests/`): (không có tệp ghép theo tên hay import)

## offscreen

- Hiển thị: `pub mod`
- Trách nhiệm: Vẽ display list ra ảnh RGBA không cần cửa sổ (screenshot, ảnh golden).
- Tệp: `src/offscreen.rs`
- Điểm vào (mục `pub` cấp tệp gốc): struct `Image`, `OffscreenConfig`, `OffscreenRenderer`
- Phụ thuộc: `display_list`, `error`, `frame`, `geometry`, `render`, `resource`, `text`
- Được dùng bởi: `headless`
- Test đơn vị trong module (`#[test]`): 4
- Test tích hợp (`tests/`):
  - `offscreen.rs` (theo tên; 26 test)
  - `budget.rs` (theo import; 10 test)
  - `clip.rs` (theo import; 8 test)
  - `hardening_repro.rs` (theo import; 16 test)
  - `hardening_repro2.rs` (theo import; 10 test)
  - `headless.rs` (theo import; 3 test)
  - `lifecycle.rs` (theo import; 4 test)
  - `limits.rs` (theo import; 6 test)
  - `qa_p5_budget.rs` (theo import; 4 test)
  - `text_spans_render.rs` (theo import; 1 test)
  - `viewport_text.rs` (theo import; 4 test)

## platform

- Hiển thị: `pub mod`
- Trách nhiệm: Cửa sổ và vòng lặp sự kiện. Event-driven: chỉ vẽ khi có `RedrawRequested`.
- Tệp: `src/platform.rs`
- Điểm vào (mục `pub` cấp tệp gốc): struct `Context`, `WindowConfig`; enum `PlatformEvent`, `RedrawMode`; trait `App`; fn `run`
- Phụ thuộc: `display_list`, `error`, `geometry`, `input`, `render`, `scheduler`, `text`, `time`
- Được dùng bởi: `headless`
- Test đơn vị trong module (`#[test]`): 32
- Test tích hợp (`tests/`):
  - `headless.rs` (theo import; 3 test)

## render

- Hiển thị: `mod` (nội bộ)
- Trách nhiệm: Bề mặt wgpu: khởi tạo, resize, xoá màu và present.
- Tệp: `src/render.rs`
- Điểm vào (mục `pub` cấp tệp gốc): struct `Gpu`, `GpuCore`, `Recovery`, `Renderer`; fn `checked_target_size`, `linear_rgba`, `physical_size`, `recovery_after`, `write_floats`; const `MAX_FRAME_RETRIES`
- Phụ thuộc: `display_list`, `error`, `frame`, `geometry`, `gpu_timer`, `graphics`, `resource`, `text`, `text_render`, `viewport`
- Được dùng bởi: `frame`, `offscreen`, `platform`, `text_render`
- Test đơn vị trong module (`#[test]`): 23
- Test tích hợp (`tests/`): (không có tệp ghép theo tên hay import)

## resource

- Hiển thị: `mod` (nội bộ)
- Trách nhiệm: Kế toán tài nguyên GPU/CPU của một bộ vẽ: ngân sách, bộ đếm bỏ/chẩn đoán, số liệu công khai. Chỉ chứa dữ liệu và phép tính thuần (không gọi wgpu), để test trực tiếp; đồ họa ở `render.rs`.
- Tệp: `src/resource.rs`
- Điểm vào (mục `pub` cấp tệp gốc): struct `Accounting`, `Diagnostics`, `ResourceBudget`, `ResourceStats`; const `BYTES_PER_QUAD`, `FLOATS_PER_QUAD`
- Re-export ở lib.rs: `Diagnostics`, `ResourceBudget`, `ResourceStats`
- Phụ thuộc: (không module nào trong crate)
- Được dùng bởi: `offscreen`, `render`, `text_render`
- Test đơn vị trong module (`#[test]`): 4
- Test tích hợp (`tests/`):
  - `resource_snapshot.rs` (theo tên; 2 test)
  - `budget.rs` (theo import; 10 test)
  - `budget_final.rs` (theo import; 4 test)
  - `budget_peak.rs` (theo import; 1 test)
  - `budget_slots.rs` (theo import; 1 test)
  - `budget_total.rs` (theo import; 3 test)
  - `lifecycle.rs` (theo import; 4 test)
  - `qa_p5_budget.rs` (theo import; 4 test)

## scheduler

- Hiển thị: `pub mod`
- Trách nhiệm: Hẹn giờ một lần theo deadline. Thuần `std`, không biết winit; chỉ dùng trong luồng vòng lặp.
- Tệp: `src/scheduler.rs`
- Điểm vào (mục `pub` cấp tệp gốc): struct `Proxy`, `Scheduler`, `TimerId`; const `MAX_TIMERS`
- Phụ thuộc: `error`
- Được dùng bởi: `headless`, `platform`
- Test đơn vị trong module (`#[test]`): 19
- Test tích hợp (`tests/`):
  - `headless.rs` (theo import; 3 test)

## text

- Hiển thị: `pub mod`
- Trách nhiệm: Đo và dàn chữ bằng cosmic-text. Kiểu của cosmic-text không lộ ra ngoài module này và `render`.
- Tệp:
  - `src/text/cache.rs`: Bộ nhớ đệm LRU các bố cục đã shape.
  - `src/text/caret.rs`: Caret, hit test và vùng chọn tính từ glyph đã dàn của một `TextLayout` (cosmic-text không có caret theo affinity dùng được, xem `docs/research/e6-spike.md`).
  - `src/text/fallback.rs`: Danh sách font dự phòng của app và bảng tên họ font dùng chung.
  - `src/text/font.rs`: Nạp font, họ generic, cấu hình font và ngân sách byte font.
  - `src/text/layout.rs`: Bố cục chữ: span, lỗi, `TextLayout` và các đường đo/dàn (có bộ nhớ đệm).
  - `src/text/mod.rs`: (gốc module, mô tả ở trên)
  - `src/text/raster.rs`: Glyph đã dàn và rasterize glyph (swash).
  - `src/text/report.rs`: Báo cáo glyph (thiếu/dự phòng) và bộ đếm của hệ thống chữ.
  - `src/text/shaping.rs`: Shaping (cosmic-text): dựng `Buffer` từ văn bản, kiểu và span.
  - `src/text/style.rs`: Kiểu chữ và quy đổi cỡ chữ (dp).
  - `src/text/tests.rs`: (test đơn vị)
- Điểm vào (mục `pub` cấp tệp gốc): struct `TextSystem`
- `pub use` ở tệp gốc: `Affinity`, `CaretPosition`, `DEFAULT_MAX_FONT_BYTES`, `FontConfig`, `FontFamily`, `FontId`, `FontMode`, `GlyphReport`, `MAX_FONTS`, `MAX_FONT_DP`, `PlacedGlyph`, `Raster`, `Span`, `TextLayout`, `TextLayoutError`, `TextStats`, `TextStyle`, `spans_for_draw`, `validate_spans`
- Phụ thuộc: `error`, `geometry`, `text_index`
- Được dùng bởi: `display_list`, `headless`, `offscreen`, `platform`, `render`, `text_render`
- Test đơn vị trong module (`#[test]`): 20
- Test tích hợp (`tests/`):
  - `text_bidi.rs` (theo tên; 12 test)
  - `text_caret.rs` (theo tên; 15 test)
  - `text_layout.rs` (theo tên; 12 test)
  - `text_pin.rs` (theo tên; 1 test)
  - `text_scripts.rs` (theo tên; 7 test)
  - `text_spans_render.rs` (theo tên; 1 test)
  - `budget.rs` (theo import; 10 test)
  - `budget_peak.rs` (theo import; 1 test)
  - `clip.rs` (theo import; 8 test)
  - `font_resolution.rs` (theo import; 24 test)
  - `hardening_repro.rs` (theo import; 16 test)
  - `hardening_repro2.rs` (theo import; 10 test)
  - `lifecycle.rs` (theo import; 4 test)
  - `limits.rs` (theo import; 6 test)
  - `offscreen.rs` (theo import; 26 test)
  - `qa_p5_budget.rs` (theo import; 4 test)
  - `resource_snapshot.rs` (theo import; 2 test)
  - `viewport_text.rs` (theo import; 4 test)

## text_index

- Hiển thị: `pub mod`
- Trách nhiệm: Chỉ số trong chuỗi: UTF-8 byte offset là chỉ số chuẩn (chuỗi do UI giữ); các hàm ở đây kiểm ranh giới ký tự/grapheme (UAX #29) và đổi qua lại giữa byte, char, grapheme và UTF-16.
- Tệp: `src/text_index.rs`
- Điểm vào (mục `pub` cấp tệp gốc): enum `Direction`, `TextIndexError`; fn `byte_to_char`, `byte_to_grapheme`, `byte_to_utf16`, `char_to_byte`, `check_char_boundary`, `check_grapheme_boundary`, `grapheme_count`, `grapheme_to_byte`, `is_grapheme_boundary`, `next_grapheme`, `prev_grapheme`, `utf16_to_byte`, `word_boundary`
- Phụ thuộc: (không module nào trong crate)
- Được dùng bởi: `text`
- Test đơn vị trong module (`#[test]`): 0
- Test tích hợp (`tests/`):
  - `text_index.rs` (theo tên; 9 test)
  - `text_bidi.rs` (theo import; 12 test)
  - `text_caret.rs` (theo import; 15 test)
  - `text_scripts.rs` (theo import; 7 test)

## text_render

- Hiển thị: `mod` (nội bộ)
- Trách nhiệm: Vẽ chữ: atlas glyph R8 (xếp theo kệ) + pipeline quad có mặt nạ alpha.
- Tệp: `src/text_render.rs`
- Điểm vào (mục `pub` cấp tệp gốc): struct `Queued`, `ShelfPacker`, `TextRenderer`; fn `create_textured_quad_pipeline`, `texture_sampler_layout`; const `ATLAS_BYTES`
- Phụ thuộc: `display_list`, `render`, `resource`, `text`
- Được dùng bởi: `render`, `viewport`
- Test đơn vị trong module (`#[test]`): 3
- Test tích hợp (`tests/`): (không có tệp ghép theo tên hay import)

## time

- Hiển thị: `pub mod`
- Trách nhiệm: Đồng hồ cho vòng lặp và scheduler. Thuần `std`, không biết winit.
- Tệp: `src/time.rs`
- Điểm vào (mục `pub` cấp tệp gốc): struct `ManualClock`, `SystemClock`; trait `Clock`
- Phụ thuộc: (không module nào trong crate)
- Được dùng bởi: `headless`, `platform`
- Test đơn vị trong module (`#[test]`): 3
- Test tích hợp (`tests/`): (không có tệp ghép theo tên hay import)

## viewport

- Hiển thị: `mod` (nội bộ)
- Trách nhiệm: Texture của viewport nhúng: vẽ nội dung vào texture riêng, ghép lên khung như một quad 1:1.
- Tệp: `src/viewport.rs`
- Điểm vào (mục `pub` cấp tệp gốc): struct `ViewportPool`
- Phụ thuộc: `text_render`
- Được dùng bởi: `render`
- Test đơn vị trong module (`#[test]`): 0
- Test tích hợp (`tests/`):
  - `viewport_text.rs` (theo tên; 4 test)

## Test tích hợp không ghép được với module nào

- `packaging.rs` (1 test)
