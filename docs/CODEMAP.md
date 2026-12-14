# CODEMAP: macon-engine

<!-- Sinh tự động bởi `tools/generate_codemap.py`: KHÔNG sửa tay. Sinh lại: `python tools/generate_codemap.py`; CI chạy `--check` và đỏ nếu tệp này lệch mã. -->

Macon Engine: nền tảng runtime và đồ họa dùng chung.

Nguồn: `crates/macon-engine/src` và `crates/macon-engine/tests` (không gồm `target/` hay dependency ngoài). Phụ thuộc lấy từ `crate::x` viết tường minh (bỏ `#[cfg(test)]`); API chỉ liệt kê mục `pub` cấp tệp gốc của module (module nội bộ: cả `pub(crate)`) và tên `pub use`, không gồm phương thức trong `impl`.

## Mục lục

- [`damage`](#damage): `mod` (nội bộ)
- [`display_list`](#display_list): `pub mod`
- [`error`](#error): `pub mod`
- [`geometry`](#geometry): `pub mod`
- [`gpu`](#gpu): `mod` (nội bộ)
- [`graphics`](#graphics): `pub mod`
- [`headless`](#headless): `pub mod`
- [`memory`](#memory): `pub mod`
- [`offscreen`](#offscreen): `pub mod`
- [`platform`](#platform): `pub mod`
- [`profile`](#profile): `pub mod`
- [`resource`](#resource): `mod` (nội bộ)
- [`runtime`](#runtime): `mod` (nội bộ)
- [`text`](#text): `pub mod`
- [`text_index`](#text_index): `pub mod`

## Thiếu tài liệu module

Không có: mọi module và tệp con đều có `//!`.

## damage

- Hiển thị: `mod` (nội bộ)
- Trách nhiệm: Damage phía CPU (ADR 0017 QĐ-8, QĐ-10; WP E-D1, E-D2): biên pixel của quad đã phát, bản ghi khung trước, diff theo segment, các điều kiện rơi về toàn khung và gộp vùng ([`merge`]).
- Tệp: `src/damage.rs`
- Điểm vào (mục `pub` cấp tệp gốc): struct `Damage`, `DamageTracker`, `FrameEnv`, `FrameEvents`, `PixelBox`; enum `FullReason`, `Mutation`; fn `add_glyph_ink`, `quad_box`, `rect_raster_quad`, `union_area`, `union_opt`; const `RECT_AA_PX`; mod `merge`, `model`, `stack_probe`
- Phụ thuộc: `display_list`, `geometry`, `text`
- Được dùng bởi: `gpu`, `offscreen`
- Test đơn vị trong module (`#[test]`): 0
- Test tích hợp (`tests/`): (không có tệp ghép theo tên hay import)

## display_list

- Hiển thị: `pub mod`
- Trách nhiệm: Display list: dữ liệu thuần mô tả những gì cần vẽ, theo đơn vị logic (dp).
- Tệp: `src/display_list.rs`
- Điểm vào (mục `pub` cấp tệp gốc): struct `Border`, `ClipGroup`, `DisplayList`, `RectPrimitive`, `SegmentKey`, `SegmentPrimitive`, `TextPrimitive`, `ViewportPrimitive`; enum `ClipShape`, `Primitive`; const `MAX_CLIP_DEPTH`, `MAX_SEGMENT_DEPTH`
- Phụ thuộc: `error`, `geometry`, `text`
- Được dùng bởi: `damage`, `gpu`, `offscreen`, `runtime`
- Test đơn vị trong module (`#[test]`): 19
- Test tích hợp (`tests/`):
  - `alpha_pixels.rs` (theo import; 11 test)
  - `budget.rs` (theo import; 10 test)
  - `budget_final.rs` (theo import; 4 test)
  - `budget_peak.rs` (theo import; 1 test)
  - `budget_slots.rs` (theo import; 1 test)
  - `budget_total.rs` (theo import; 3 test)
  - `clip.rs` (theo import; 8 test)
  - `hardening_repro.rs` (theo import; 16 test)
  - `hardening_repro2.rs` (theo import; 10 test)
  - `headless.rs` (theo import; 6 test)
  - `lifecycle.rs` (theo import; 4 test)
  - `limits.rs` (theo import; 6 test)
  - `offscreen.rs` (theo import; 30 test)
  - `qa_p5_budget.rs` (theo import; 4 test)
  - `resource_snapshot.rs` (theo import; 3 test)
  - `text_color.rs` (theo import; 18 test)
  - `text_layout.rs` (theo import; 12 test)
  - `text_rtl_golden.rs` (theo import; 2 test)
  - `text_spans_render.rs` (theo import; 1 test)
  - `viewport_text.rs` (theo import; 4 test)

## error

- Hiển thị: `pub mod`
- Trách nhiệm: Lỗi của engine. Không để lộ kiểu của `winit` hay `wgpu`.
- Tệp: `src/error.rs`
- Điểm vào (mục `pub` cấp tệp gốc): enum `Error`
- Re-export ở lib.rs: `Error`
- Phụ thuộc: (không module nào trong crate)
- Được dùng bởi: `display_list`, `gpu`, `graphics`, `headless`, `offscreen`, `platform`, `resource`, `runtime`, `text`
- Test đơn vị trong module (`#[test]`): 1
- Test tích hợp (`tests/`):
  - `alpha_pixels.rs` (theo import; 11 test)
  - `budget.rs` (theo import; 10 test)
  - `budget_final.rs` (theo import; 4 test)
  - `budget_peak.rs` (theo import; 1 test)
  - `budget_total.rs` (theo import; 3 test)
  - `font_resolution.rs` (theo import; 24 test)
  - `hardening_repro.rs` (theo import; 16 test)
  - `headless.rs` (theo import; 6 test)
  - `headless_clipboard.rs` (theo import; 7 test)
  - `headless_script.rs` (theo import; 8 test)
  - `image_decode.rs` (theo import; 20 test)
  - `limits.rs` (theo import; 6 test)
  - `offscreen.rs` (theo import; 30 test)
  - `qa_p5_budget.rs` (theo import; 4 test)
  - `resource_snapshot.rs` (theo import; 3 test)
  - `text_color.rs` (theo import; 18 test)
  - `viewport_text.rs` (theo import; 4 test)

## geometry

- Hiển thị: `pub mod`
- Trách nhiệm: Kiểu hình học theo đơn vị logic (dp).
- Tệp: `src/geometry.rs`
- Điểm vào (mục `pub` cấp tệp gốc): struct `Color`, `Point`, `Rect`, `Size`
- Phụ thuộc: (không module nào trong crate)
- Được dùng bởi: `damage`, `display_list`, `gpu`, `graphics`, `headless`, `offscreen`, `platform`, `runtime`, `text`
- Test đơn vị trong module (`#[test]`): 2
- Test tích hợp (`tests/`):
  - `alpha_pixels.rs` (theo import; 11 test)
  - `api_hygiene.rs` (theo import; 12 test)
  - `budget.rs` (theo import; 10 test)
  - `budget_final.rs` (theo import; 4 test)
  - `budget_peak.rs` (theo import; 1 test)
  - `budget_slots.rs` (theo import; 1 test)
  - `budget_total.rs` (theo import; 3 test)
  - `clip.rs` (theo import; 8 test)
  - `font_resolution.rs` (theo import; 24 test)
  - `hardening_repro.rs` (theo import; 16 test)
  - `hardening_repro2.rs` (theo import; 10 test)
  - `headless.rs` (theo import; 6 test)
  - `headless_clipboard.rs` (theo import; 7 test)
  - `headless_script.rs` (theo import; 8 test)
  - `lifecycle.rs` (theo import; 4 test)
  - `limits.rs` (theo import; 6 test)
  - `offscreen.rs` (theo import; 30 test)
  - `qa_p5_budget.rs` (theo import; 4 test)
  - `resource_snapshot.rs` (theo import; 3 test)
  - `text_bidi.rs` (theo import; 12 test)
  - `text_bidi_marks.rs` (theo import; 4 test)
  - `text_caret.rs` (theo import; 15 test)
  - `text_color.rs` (theo import; 18 test)
  - `text_layout.rs` (theo import; 12 test)
  - `text_rtl_golden.rs` (theo import; 2 test)
  - `text_scripts.rs` (theo import; 7 test)
  - `text_spans_render.rs` (theo import; 1 test)
  - `viewport_text.rs` (theo import; 4 test)

## gpu

- Hiển thị: `mod` (nội bộ)
- Trách nhiệm: Toàn bộ phần GPU của engine (wgpu), chia theo trách nhiệm:
- Tệp:
  - `src/gpu/batch.rs`: Gộp lệnh vẽ liên tiếp cùng loại thành lượt vẽ (giữ thứ tự lớp) và chia instance thành các buffer không vượt giới hạn của device.
  - `src/gpu/clip.rs`: Vùng clip theo pixel vật lý cho scissor (E5.1).
  - `src/gpu/context.rs`: Ngữ cảnh GPU: thiết bị, hàng đợi, pipeline hình và trạng thái riêng của một bộ vẽ (atlas chữ, pool viewport, kế toán ngân sách, chẩn đoán). Việc vẽ nằm ở `draw.rs`, bề mặt cửa sổ ở `surface.rs`.
  - `src/gpu/damage_tests.rs`: Mô hình CPU tham chiếu của damage (chỉ test; ADR 0017 QĐ-8, WP E-D1).
  - `src/gpu/draw.rs`: Vẽ một lớp: dựng instance từ display list (hình, chữ, viewport lồng nhau), gộp lượt vẽ, ghi buffer và submit. Dùng chung cho bề mặt cửa sổ và vẽ offscreen.
  - `src/gpu/frame.rs`: Kết quả của MỘT khung vẽ, thống nhất cho đường cửa sổ và đường offscreen. Chỉ chứa phép ánh xạ thuần (không gọi GPU) để test trực tiếp; nơi vẽ ở `gpu/surface.rs` và `offscreen.rs`.
  - `src/gpu/frame_timer.rs`: Đo thời gian GPU mỗi lần thử khung KHÔNG CHẶN (ADR 0017 QĐ-15), dùng cho cả cửa sổ lẫn offscreen ở mức `ProfileLevel::GpuTimings`.
  - `src/gpu/instance.rs`: Dữ liệu gửi lên GPU: đổi màu sRGB sang tuyến tính và mã hoá instance (16 f32) của hình chữ nhật.
  - `src/gpu/lock.rs`: Khóa toàn cục tuần tự hoá vòng đời GPU (tạo/dùng/huỷ device) trong một tiến trình.
  - `src/gpu/mod.rs`: (gốc module, mô tả ở trên)
  - `src/gpu/pipeline.rs`: Pipeline render dùng chung: hình chữ nhật, và quad có texture (atlas glyph, viewport).
  - `src/gpu/recovery.rs`: Phục hồi khi không lấy được khung từ bề mặt, và giới hạn vẽ lại (bề mặt, atlas glyph).
  - `src/gpu/scope.rs`: Error scope đồng bộ quanh MỘT khung: gom lỗi hết bộ nhớ và lỗi validation của mọi lệnh GPU chạy trong closure (cấu hình lại bề mặt, lấy texture, cấp phát, vẽ), để báo đúng khung thay vì chỉ in ra stderr.
  - `src/gpu/surface.rs`: Bề mặt cửa sổ wgpu: khởi tạo, cấu hình lại khi resize hoặc mất bề mặt, present.
  - `src/gpu/target.rs`: Kích thước đích vẽ theo pixel vật lý: đổi từ dp (một lần), kiểm giới hạn texture, đặt viewport.
  - `src/gpu/text_render.rs`: Vẽ chữ: atlas glyph R8 (xếp theo kệ) + pipeline quad có mặt nạ alpha, và atlas RGBA8 (tạo lười, tính vào ngân sách) cho glyph màu (emoji bitmap, COLR v0).
  - `src/gpu/textures.rs`: Kho texture thật của một bộ vẽ (ADR 0013, ADR 0015 QĐ-3..QĐ-5): phần GPU (`wgpu::Texture`) của kho thuần CPU `graphics::texture::Textures`, byte qua sổ `ResourceLedger` của chính kho.
  - `src/gpu/timer.rs`: Đo thời gian GPU của các lớp vẽ bằng timestamp query. Chỉ để benchmark: mặc định tắt, và chỉ có khi adapter hỗ trợ `TIMESTAMP_QUERY`. Bật thì mỗi lớp vẽ phải chờ GPU xong (đồng bộ) nên làm chậm khung; đừng bật trong ứng dụng thật.
  - `src/gpu/unpremultiply.rs`: Đầu ra cho bề mặt `PostMultiplied` (ADR 0015 QĐ-8, "Surface — alpha mode"): trình ghép tự nhân alpha nên bề mặt phải chứa alpha THẲNG, còn mọi pipeline ghi premultiplied tuyến tính. Khung được vẽ vào một đích trung gian cỡ bề mặt, cùng định dạng (pipeline dựng cho định dạng đó), rồi pass cuối (`unpremultiply.wgsl`) chia RGB cho alpha trong không gian tuyến tính khi chép lên bề mặt. Chỉ bề mặt `PostMultiplied` dùng module này; mode khác vẽ thẳng lên bề mặt như trước.
  - `src/gpu/viewport.rs`: Texture của viewport nhúng: vẽ nội dung vào texture riêng, ghép lên khung như một quad 1:1.
- Điểm vào (mục `pub` cấp tệp gốc): mod `damage_tests`
- `pub use` ở tệp gốc: `Fault`, `FaultPoint`, `Gpu`, `MAX_FRAME_RETRIES`, `MAX_PENDING_UPLOAD_BYTES`, `Renderer`, `arm_fault`, `checked_target_size`, `drawn_outcome`, `lock_gpu`, `offscreen_result`, `presented_attempt_outcome`, `recovery_after`, `set_destroy_hook`, `set_lock_hook`, `set_test_blit_tint`, `surface_attempt_outcome`, `surface_failure_outcome`, `test_gpu`, `test_watchdog`
- Phụ thuộc: `damage`, `display_list`, `error`, `geometry`, `graphics`, `memory`, `profile`, `resource`, `runtime`, `text`
- Được dùng bởi: `offscreen`, `platform`
- Test đơn vị trong module (`#[test]`): 89
- Test tích hợp (`tests/`): (không có tệp ghép theo tên hay import)

## graphics

- Hiển thị: `pub mod`
- Trách nhiệm: Graphics 2D (E5): logic vẽ riêng từng tính năng, tách khỏi `gpu/`.
- Tệp:
  - `src/graphics/golden_cpu.rs`: Ảnh tham chiếu sinh bằng CPU cho gradient và path (chỉ test). Tất định, không cần GPU, chạy ở mọi job CI. Ảnh nằm trong `tests/golden/cpu/` và là đích so sánh (dung sai 3/255 mỗi kênh, như golden hiện có) cho bộ vẽ GPU khi phần GPU của E5.4/E5.6 xong; hiện test này chỉ khoá bộ nội suy gradient và bộ tessellation path khỏi thay đổi ngoài ý muốn (dung sai CPU với CPU là 1/255 cho khác biệt `powf` giữa nền tảng).
  - `src/graphics/gradient.rs`: Gradient (E5.6), phần thuần CPU: kiểu, kiểm tra dữ liệu và bộ nội suy chuẩn trên CPU.
  - `src/graphics/image.rs`: Ảnh làm nguồn vẽ (E5.3), phần thuần CPU: giải mã PNG có giới hạn và tay cầm có generation.
  - `src/graphics/mod.rs`: (gốc module, mô tả ở trên)
  - `src/graphics/path.rs`: Path 2D (E5.4), phần thuần CPU: dựng path có kiểm tra và tessellation bằng `lyon_tessellation`.
  - `src/graphics/shadow_ref/tests.rs`: (test đơn vị)
  - `src/graphics/shadow_ref.rs`: Tham chiếu CPU cho bóng đổ của hình chữ nhật bo góc (chỉ test, không thuộc API công khai, không đổi hành vi sản phẩm). Tất định, tính bằng `f64`, không cần GPU, không thêm phụ thuộc. Là đích so sánh cho bóng giải tích của bộ vẽ GPU (bóng ngoài/bóng trong của hình chữ nhật bo góc) và cho các test biên của chuỗi hiệu ứng.
  - `src/graphics/texture/ownership_model.rs`: Mô hình sở hữu ngẫu nhiên (Codex wp-t1-r4, kiểm chứng độc lập): viết từ các bất biến của ADR 0015 (QĐ-4, QĐ-5) và ADR 0013 (QĐ-5), **không** từ cấu trúc của `ResourceLedger` hay `Textures`.
  - `src/graphics/texture/tests.rs`: (test đơn vị)
  - `src/graphics/texture.rs`: Texture của ứng dụng (ADR 0013): các kiểu công khai ([`TextureHandle`], [`TextureStatus`], [`TextureFailure`], [`TextureInfo`]; dùng qua `OffscreenRenderer::create_texture` và các hàm cùng nhóm), và phần thuần CPU của kho: kiểm kích thước, nhân alpha CPU, vòng đời tạo/cập nhật/huỷ với trạng thái và `content_revision` của ADR 0013 QĐ-5 trên `ResourceTable` và `ResourceLedger` (ADR 0015 QĐ-2, QĐ-4, QĐ-13).
- Điểm vào (mục `pub` cấp tệp gốc): mod `gradient`, `image`, `path`, `texture`
- Phụ thuộc: `error`, `geometry`, `memory`, `resource`
- Được dùng bởi: `gpu`, `offscreen`
- Test đơn vị trong module (`#[test]`): 158
- Test tích hợp (`tests/`):
  - `image_decode.rs` (theo import; 20 test)

## headless

- Hiển thị: `pub mod`
- Trách nhiệm: Chạy một `App` không cửa sổ: cùng trait `App`, cùng `Context`, cùng `LoopState`/hẹn giờ/`Proxy` với đường cửa sổ. Dùng cho test animation, screenshot và CI không có màn hình.
- Tệp: `src/headless.rs`
- Điểm vào (mục `pub` cấp tệp gốc): struct `HeadlessConfig`, `HeadlessRunner`, `InputScript`; enum `TimeMode`; fn `run`; const `DEFAULT_MAX_EVENTS`, `MAX_SCRIPT_EVENTS`
- Phụ thuộc: `error`, `geometry`, `memory`, `offscreen`, `profile`, `resource`, `runtime`, `text`
- Được dùng bởi: (không module nào trong crate)
- Test đơn vị trong module (`#[test]`): 75
- Test tích hợp (`tests/`):
  - `headless.rs` (theo tên; 6 test)
  - `headless_clipboard.rs` (theo tên; 7 test)
  - `headless_script.rs` (theo tên; 8 test)
  - `alpha_pixels.rs` (theo import; 11 test)
  - `api_hygiene.rs` (theo import; 12 test)

## memory

- Hiển thị: `pub mod`
- Trách nhiệm: Sổ cái bộ nhớ cache dùng chung (ADR 0017 QĐ-12, QĐ-12.1–12.4): đăng ký cache, đặt trước byte trước khi cấp phát, chia hạn mức theo loại, hồ sơ bộ nhớ và mức áp lực. Dữ liệu thuần, không gọi `wgpu`/`winit`.
- Tệp:
  - `src/memory/mod.rs`: (gốc module, mô tả ở trên)
  - `src/memory/tests.rs`: (test đơn vị)
- Điểm vào (mục `pub` cấp tệp gốc): struct `CacheDesc`, `CacheHandle`, `CacheStats`, `KindStats`, `MemoryLedger`, `MemoryStats`; enum `CacheError`, `CacheKind`, `MemoryPressure`, `MemoryProfile`, `Reservation`; fn `limit_for`; const `TEXT_LAYOUT_INTERIM_LIMIT`
- Phụ thuộc: (không module nào trong crate)
- Được dùng bởi: `gpu`, `graphics`, `headless`, `offscreen`, `platform`, `resource`, `runtime`, `text`
- Test đơn vị trong module (`#[test]`): 22
- Test tích hợp (`tests/`): (không có tệp ghép theo tên hay import)

## offscreen

- Hiển thị: `pub mod`
- Trách nhiệm: Vẽ display list ra ảnh RGBA không cần cửa sổ (screenshot, ảnh golden).
- Tệp: `src/offscreen.rs`
- Điểm vào (mục `pub` cấp tệp gốc): struct `Image`, `OffscreenConfig`, `OffscreenRenderer`
- Phụ thuộc: `damage`, `display_list`, `error`, `geometry`, `gpu`, `graphics`, `memory`, `profile`, `resource`, `text`
- Được dùng bởi: `headless`
- Test đơn vị trong module (`#[test]`): 21
- Test tích hợp (`tests/`):
  - `offscreen.rs` (theo tên; 30 test)
  - `alpha_pixels.rs` (theo import; 11 test)
  - `api_hygiene.rs` (theo import; 12 test)
  - `budget.rs` (theo import; 10 test)
  - `clip.rs` (theo import; 8 test)
  - `hardening_repro.rs` (theo import; 16 test)
  - `hardening_repro2.rs` (theo import; 10 test)
  - `headless.rs` (theo import; 6 test)
  - `lifecycle.rs` (theo import; 4 test)
  - `limits.rs` (theo import; 6 test)
  - `qa_p5_budget.rs` (theo import; 4 test)
  - `text_color.rs` (theo import; 18 test)
  - `text_rtl_golden.rs` (theo import; 2 test)
  - `text_spans_render.rs` (theo import; 1 test)
  - `viewport_text.rs` (theo import; 4 test)

## platform

- Hiển thị: `pub mod`
- Trách nhiệm: Cửa sổ và vòng lặp sự kiện. Event-driven: chỉ vẽ khi có `RedrawRequested`.
- Tệp:
  - `src/platform/clipboard.rs`: Clipboard văn bản của hệ điều hành qua `arboard` (ADR 0016 QĐ-9, phương án A). Chỉ đường cửa sổ dùng; quy tắc (cử chỉ, focus, giới hạn byte, chuẩn hoá kết quả) nằm ở `runtime::clipboard`, ở đây chỉ gọi OS và đổi lỗi.
  - `src/platform/input.rs`: Ánh xạ input của winit sang kiểu của Macon (chỗ DUY NHẤT đổi kiểu winit thành input của engine).
  - `src/platform/mod.rs`: (gốc module, mô tả ở trên)
- Điểm vào (mục `pub` cấp tệp gốc): fn `run`
- `pub use` ở tệp gốc: `App`, `Context`, `PlatformEvent`, `RedrawMode`, `WindowConfig`
- Phụ thuộc: `error`, `geometry`, `gpu`, `memory`, `profile`, `resource`, `runtime`, `text`
- Được dùng bởi: (không module nào trong crate)
- Test đơn vị trong module (`#[test]`): 81
- Test tích hợp (`tests/`):
  - `alpha_pixels.rs` (theo import; 11 test)
  - `api_hygiene.rs` (theo import; 12 test)
  - `headless.rs` (theo import; 6 test)
  - `headless_clipboard.rs` (theo import; 7 test)
  - `headless_script.rs` (theo import; 8 test)

## profile

- Hiển thị: `pub mod`
- Trách nhiệm: Profiler khung (ADR 0017 QĐ-14, QĐ-14.1, QĐ-15): số đo của MỘT lần thử khung ([`FrameStats`]), mức đo ([`ProfileLevel`]) và bảng p50/p95/p99 dựng từ một chuỗi `FrameStats` ([`FrameReport`]).
- Tệp: `src/profile.rs`
- Điểm vào (mục `pub` cấp tệp gốc): struct `FrameReport`, `FrameStats`, `GpuSample`, `Percentiles`; enum `FrameAttemptOutcome`, `ProfileLevel`
- Phụ thuộc: `text`
- Được dùng bởi: `gpu`, `headless`, `offscreen`, `platform`, `runtime`
- Test đơn vị trong module (`#[test]`): 12
- Test tích hợp (`tests/`):
  - `api_hygiene.rs` (theo import; 12 test)
  - `headless.rs` (theo import; 6 test)
  - `offscreen.rs` (theo import; 30 test)

## resource

- Hiển thị: `mod` (nội bộ)
- Trách nhiệm: Kế toán tài nguyên GPU/CPU của một bộ vẽ: ngân sách, bộ đếm bỏ/chẩn đoán, số liệu công khai. Chỉ chứa dữ liệu và phép tính thuần (không gọi wgpu), để test trực tiếp; đồ họa ở `gpu/`.
- Tệp:
  - `src/resource/ledger/tests.rs`: (test đơn vị)
  - `src/resource/ledger.rs`: Sổ byte duy nhất của một bộ vẽ (ADR 0015 QĐ-4): tầng 1 và tầng 3, một đường cấp, chỗ tạm RAII, một vòng đời giải phóng.
  - `src/resource/mod.rs`: (gốc module, mô tả ở trên)
  - `src/resource/table/tests.rs`: (test đơn vị)
  - `src/resource/table.rs`: Bảng tay cầm có thế hệ dùng chung cho tài nguyên của một bộ vẽ (ADR 0015 QĐ-2).
- Điểm vào (mục `pub` cấp tệp gốc): struct `Accounting`, `Diagnostics`, `GpuHealth`, `ResourceBudget`, `ResourceStats`; fn `surface_bytes_estimate`; const `BYTES_PER_QUAD`, `FLOATS_PER_QUAD`; mod `ledger`, `table`
- Re-export ở lib.rs: `Diagnostics`, `ResourceBudget`, `ResourceStats`
- Phụ thuộc: `error`, `memory`
- Được dùng bởi: `gpu`, `graphics`, `headless`, `offscreen`, `platform`, `runtime`
- Test đơn vị trong module (`#[test]`): 56
- Test tích hợp (`tests/`):
  - `resource_snapshot.rs` (theo tên; 3 test)
  - `api_hygiene.rs` (theo import; 12 test)
  - `budget.rs` (theo import; 10 test)
  - `budget_final.rs` (theo import; 4 test)
  - `budget_peak.rs` (theo import; 1 test)
  - `budget_slots.rs` (theo import; 1 test)
  - `budget_total.rs` (theo import; 3 test)
  - `lifecycle.rs` (theo import; 4 test)
  - `qa_p5_budget.rs` (theo import; 4 test)
  - `text_color.rs` (theo import; 18 test)

## runtime

- Hiển thị: `mod` (nội bộ)
- Trách nhiệm: Runtime dùng chung cho mọi backend (cửa sổ winit, headless): hẹn giờ, đồng hồ. Không biết `winit`/`wgpu`.
- Tệp:
  - `src/runtime/clipboard.rs`: Clipboard văn bản (ADR 0016 QĐ-8): kiểu lỗi, giới hạn byte, cổng cử chỉ người dùng + focus và logic áp lệnh sau `App::event`. Hàm thuần, không biết `winit` hay clipboard của hệ điều hành: phần gọi OS nằm ở `platform`, headless dùng clipboard trong bộ nhớ, nên mọi quy tắc test được trên mọi nền.
  - `src/runtime/conformance.rs`: App và chuỗi sự kiện chuẩn dùng chung cho test "đường cửa sổ mô phỏng" và "headless" nhận cùng một chuỗi sự kiện.
  - `src/runtime/context.rs`: `Context`: công cụ ứng dụng dùng trong `App::event`. Không biết `winit`.
  - `src/runtime/event.rs`: Sự kiện nền tảng theo kiểu của Macon, `App` và cấu hình cửa sổ. Không biết `winit`.
  - `src/runtime/frame.rs`: Kết quả của MỘT khung vẽ (kiểu dữ liệu thuần, không biết wgpu): runtime báo cho ứng dụng bằng `PlatformEvent::Frame`; phép ánh xạ từ kết quả GPU nằm ở `gpu/frame.rs`.
  - `src/runtime/input.rs`: Input thô theo kiểu của Macon (không lộ `winit`). Vị trí và delta cuộn tính bằng dp.
  - `src/runtime/loop_state.rs`: Trạng thái vòng lặp (khi nào xin khung mới), lệnh của ứng dụng và hẹn giờ đến hạn. Không biết `winit`: test bằng bộ đếm khung mà không cần cửa sổ.
  - `src/runtime/mod.rs`: (gốc module, mô tả ở trên)
  - `src/runtime/scheduler.rs`: Hẹn giờ một lần theo deadline. Thuần `std`, không biết winit; chỉ dùng trong luồng vòng lặp.
  - `src/runtime/time.rs`: Đồng hồ cho vòng lặp và scheduler. Thuần `std`, không biết winit.
  - `src/runtime/title.rs`: Tiêu đề cửa sổ: lọc chuỗi không tin cậy và quyết định "đổi thì áp". Hàm thuần, không biết `winit`, nên test không cần cửa sổ.
- Điểm vào (mục `pub` cấp tệp gốc): mod `clipboard`, `conformance`, `context`, `event`, `frame`, `input`, `loop_state`, `scheduler`, `time`, `title`
- Re-export ở lib.rs: `FrameOutcome`, `RetryReason`, `clipboard`, `input`, `scheduler`, `time`
- Phụ thuộc: `display_list`, `error`, `geometry`, `memory`, `profile`, `resource`, `text`
- Được dùng bởi: `gpu`, `headless`, `platform`
- Test đơn vị trong module (`#[test]`): 56
- Test tích hợp (`tests/`):
  - `api_hygiene.rs` (theo import; 12 test)
  - `headless.rs` (theo import; 6 test)
  - `headless_clipboard.rs` (theo import; 7 test)
  - `headless_script.rs` (theo import; 8 test)

## text

- Hiển thị: `pub mod`
- Trách nhiệm: Đo và dàn chữ bằng cosmic-text. Kiểu của cosmic-text không lộ ra ngoài module này và `render`.
- Tệp:
  - `src/text/bench_draw.rs`: Bench CPU của đường VẼ chữ (`spans_for_draw` + `layout_spans`, đúng như bộ vẽ GPU gọi) trên tải lưới terminal của ví dụ `term_grid_bench`, ở scale tuỳ ý (API công khai chỉ dàn ở scale 1).
  - `src/text/cache.rs`: Bộ nhớ đệm các bố cục đã shape: LRU bảng băm (vùng chính) cộng vùng thử nhỏ cho chuỗi thấy lần đầu khi đã đầy; giới hạn tổng theo số mục và theo byte thật; tra cứu không cấp phát. Gắn sổ cái bộ nhớ (ADR 0017 QĐ-12) thì đặt trước byte trước khi lưu mục, tự đuổi LRU khi bị từ chối, và vẫn bị từ chối thì không lưu.
  - `src/text/cache_tests.rs`: Test bộ nhớ đệm layout: tương đương hành vi bản cũ (`Vec` tuyến tính), LRU, giới hạn byte, khoá, vùng thử và bộ lọc "đã thấy" chống chuỗi dùng một lần.
  - `src/text/caret.rs`: Caret, hit test và vùng chọn tính từ glyph đã dàn của một `TextLayout` (cosmic-text không có caret theo affinity dùng được, xem `docs/research/e6-spike.md`).
  - `src/text/color.rs`: Nhận biết glyph màu mà backend (swash) KHÔNG vẽ được: COLR v1 và SVG. Swash chỉ hỗ trợ COLR v0, CBDT/sbix (bitmap); với COLR v1/SVG nó trả ảnh mặt nạ của glyph nền (hoặc rỗng), tức là một hình đơn sắc sai, im lặng. Ta tự đọc hai bảng (chỉ đọc, kiểm biên, không `unsafe`) để biết glyph có thuộc COLR v1 / SVG không, và đếm chúng là "không hỗ trợ" thay vì vẽ sai.
  - `src/text/fallback.rs`: Danh sách font dự phòng của app và bảng tên họ font dùng chung.
  - `src/text/font.rs`: Nạp font, họ generic, cấu hình font và ngân sách byte font.
  - `src/text/footprint.rs`: Kế toán bộ nhớ THẬT của một bố cục chữ (ADR 0017 QĐ-13): cộng dung lượng các vùng nhớ bố cục giữ, đọc từ chính dữ liệu (dung lượng `Vec` của dòng, glyph đã shape, glyph đã dàn, điểm dừng caret, độ dài chuỗi), cộng phần đầu `Arc` và một phụ phí cố định mỗi khối cấp phát.
  - `src/text/generation_tests.rs`: Test thế hệ chữ (`TextSystem::generation`, E-TEXTGEN): tăng đơn điệu, tăng đúng ở các điểm đổi font, không tăng khi chỉ đo/vẽ/đổi scale/đuổi cache, và đột biến (bỏ một điểm tăng) làm test đỏ.
  - `src/text/layout.rs`: Bố cục chữ: span, lỗi, `TextLayout` và các đường đo/dàn (có bộ nhớ đệm).
  - `src/text/mod.rs`: (gốc module, mô tả ở trên)
  - `src/text/raster.rs`: Glyph đã dàn và rasterize glyph (swash).
  - `src/text/report.rs`: Báo cáo glyph (thiếu/dự phòng) và bộ đếm của hệ thống chữ.
  - `src/text/shaping.rs`: Shaping (cosmic-text): dựng `Buffer` từ văn bản, kiểu và span.
  - `src/text/style.rs`: Kiểu chữ và quy đổi cỡ chữ (dp).
  - `src/text/tests.rs`: (test đơn vị)
- Điểm vào (mục `pub` cấp tệp gốc): struct `TextSystem`
- `pub use` ở tệp gốc: `Affinity`, `CaretPosition`, `DEFAULT_MAX_FONT_BYTES`, `FontConfig`, `FontFamily`, `FontId`, `FontMode`, `FontStyle`, `FontWeight`, `GlyphReport`, `MAX_FONTS`, `MAX_FONT_DP`, `PlacedGlyph`, `Raster`, `Span`, `TextLayout`, `TextLayoutError`, `TextStats`, `TextStyle`, `spans_for_draw`, `validate_spans`
- Phụ thuộc: `error`, `geometry`, `memory`, `text_index`
- Được dùng bởi: `damage`, `display_list`, `gpu`, `headless`, `offscreen`, `platform`, `profile`, `runtime`
- Test đơn vị trong module (`#[test]`): 98
- Test tích hợp (`tests/`):
  - `text_bidi.rs` (theo tên; 12 test)
  - `text_bidi_marks.rs` (theo tên; 4 test)
  - `text_caret.rs` (theo tên; 15 test)
  - `text_cjk.rs` (theo tên; 5 test)
  - `text_color.rs` (theo tên; 18 test)
  - `text_layout.rs` (theo tên; 12 test)
  - `text_pin.rs` (theo tên; 1 test)
  - `text_rtl_golden.rs` (theo tên; 2 test)
  - `text_scripts.rs` (theo tên; 7 test)
  - `text_spans_render.rs` (theo tên; 1 test)
  - `text_system_font.rs` (theo tên; 4 test)
  - `alpha_pixels.rs` (theo import; 11 test)
  - `budget.rs` (theo import; 10 test)
  - `budget_peak.rs` (theo import; 1 test)
  - `clip.rs` (theo import; 8 test)
  - `font_resolution.rs` (theo import; 24 test)
  - `hardening_repro.rs` (theo import; 16 test)
  - `hardening_repro2.rs` (theo import; 10 test)
  - `lifecycle.rs` (theo import; 4 test)
  - `limits.rs` (theo import; 6 test)
  - `offscreen.rs` (theo import; 30 test)
  - `qa_p5_budget.rs` (theo import; 4 test)
  - `resource_snapshot.rs` (theo import; 3 test)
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
  - `text_bidi_marks.rs` (theo import; 4 test)
  - `text_caret.rs` (theo import; 15 test)
  - `text_cjk.rs` (theo import; 5 test)
  - `text_scripts.rs` (theo import; 7 test)

## Test tích hợp không ghép được với module nào

- `packaging.rs` (1 test)
