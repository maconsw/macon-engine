# CODEMAP: macon-engine

<!-- Sinh tự động bởi `tools/generate_codemap.py` cùng `docs/CODEMAP.json`: KHÔNG sửa tay. Sinh lại: `python tools/generate_codemap.py`; CI chạy `--check` và đỏ nếu một trong hai tệp lệch mã. -->

Macon Engine: nền tảng runtime và đồ họa dùng chung.

Tổng quan kiến trúc (viết tay: các tầng, hành trình một khung, vòng đời tài nguyên, ranh giới, trạng thái tính năng): [`docs/ARCHITECTURE.md`](../docs/ARCHITECTURE.md). Tệp này là bảng tra cứu sinh từ mã.

## Mục lục theo nhóm chức năng

- Ứng dụng, vòng lặp và nền tảng: [`runtime`](#runtime), [`platform`](#platform), [`headless`](#headless), [`time`](#time)
- Mô tả cảnh (dữ liệu thuần, theo dp): [`display_list`](#display_list), [`geometry`](#geometry), [`graphics`](#graphics), [`text`](#text), [`text_index`](#text_index)
- Vẽ (GPU, offscreen, damage phía CPU): [`gpu`](#gpu), [`offscreen`](#offscreen), [`damage`](#damage)
- Tài nguyên, bộ nhớ và chẩn đoán: [`resource`](#resource), [`memory`](#memory), [`profile`](#profile), [`error`](#error)
- Shader: [Shader (WGSL)](#shader-wgsl) (8 tệp `.wgsl`)

Nguồn: cây module của `crates/macon-engine/src` (theo `mod x;` từ `lib.rs`: `foo.rs` cùng thư mục `foo/`, `foo/mod.rs`, tệp nạp bằng `#[path]`) và `crates/macon-engine/tests/*.rs`; không gồm `target/` hay dependency ngoài. Đường dẫn tương đối thư mục crate.

Cách đọc:

- Nhãn: tệp, mục hay phương thức không ghi nhãn là `production`; `test-only` là phạm vi của `cfg(test)`: mục sau `#[cfg(test)]`, thân khối có `#![cfg(test)]` ở đầu khối, cả tệp khi `#![cfg(test)]` ở đầu tệp, và mọi tệp con của module khai báo trong các phạm vi đó; tệp nạp ở nhiều module có mặt ở từng module, nhãn theo ngữ cảnh nạp của module đó; `experimental` là `#[doc(hidden)]` hoặc dòng `//! Trạng thái: experimental` đầu tệp. Không có nhãn `planned` (mã chưa có quy ước TODO/ADR liên kết để suy ra).
- Trách nhiệm: đoạn đầu của `//!` ở tệp gốc; nếu đoạn đầu kết thúc bằng `:` và đoạn kế là danh sách thì danh sách đó đi kèm (cùng quy ước cho mô tả tệp).
- Tệp: theo đường dẫn; module có bảng nhóm (`FILE_GROUPS` trong `tools/generate_codemap.py`, hiện là `gpu`) liệt kê tệp theo nhóm chức năng, bảng lệch cây mã thì bộ sinh dừng.
- API: mục `pub` cấp tệp gốc của module (module nội bộ: mọi `pub(..)`) và lá `pub use`, kèm dòng là liên kết tương đối tới dòng mã (dạng `[L12](<tệp>#L12)`, mở được trên GitHub).
- Phương thức: `impl Type` liệt kê phương thức hiển thị như API; `impl Trait for Type` liệt kê mọi `fn`. Chỉ khối `impl` cấp tệp trong tệp không phải test-only (với module nội tuyến `mod m { }` ở `lib.rs`: khối `impl` trực tiếp trong thân khối).
- Phụ thuộc: cạnh `a -> b` khi mã không phải test của `a` nhắc tới `b` qua `crate::b` (cả trong biểu thức), nhóm `use crate::{..}`, `super::`/`self::`, bí danh `use .. as x`, tên re-export ở `lib.rs`, `$crate::b`, `pub use`. `tools/check_boundaries.py` dùng chung bộ quét này nhưng ở chế độ bảo thủ (thêm module theo vị trí tệp và tên viết sau `crate::`), nên đồ thị của cổng kiến trúc có thể có thêm cạnh không có ở đây.
- Test đơn vị: số `#[test]` trong mọi tệp của module (kể cả test-only); test tích hợp ghép theo tên tệp hoặc theo import `macon_engine::x`.

Giới hạn (quét văn bản, không phải parser Rust): mục và đường dẫn do macro sinh không thấy (trừ `$crate::x` viết sẵn); `use crate::x::*` tính là cạnh tới `x`; bí danh có hiệu lực cả tệp; `cfg` khác `#[cfg(test)]` không được đánh giá; `impl` lồng trong hàm hay `mod { }` không được liệt kê, trừ `impl` trực tiếp trong thân module nội tuyến cấp cao `mod m { }` ở `lib.rs`; không xét hiển thị của kiểu khi liệt kê phương thức; test ghép theo import chỉ cho biết có dùng, không phải bao phủ; ghi: nguyên tử theo từng tệp, không nguyên tử giữa hai tệp và không có khoá, hai lượt ghi đồng thời vào cùng đích có thể để cặp lệch: chạy một lượt tại một thời điểm; `--check` phát hiện lệch (so hai tệp trên đĩa, không so commit).

## Dữ liệu máy đọc (`docs/CODEMAP.json`)

Sinh cùng lúc và từ cùng mô hình dữ liệu với tệp này; khoá sắp xếp, LF, không dấu thời gian. `schema_version` 1:

- gốc: `schema_version` (int), `crate`, `doc` (str), `modules` (list), `missing_docs` (list str), `module_groups` (list `{title, modules (list str)}`: mục lục theo nhóm chức năng, nhóm cuối `Chưa xếp nhóm` nếu có module ngoài bảng), `shaders` (list, xem dưới), `unmatched_integration_tests` (list `{file, tests}`), `src_tests` (int: số `#[test]` trong mọi tệp `.rs` dưới `src/`, mỗi tệp một lần, gồm `lib.rs`; khác tổng `tests.unit` của các module, vốn đếm theo thân khối và theo từng module nạp tệp).
- `modules[]`: `name`, `visibility` (`pub` | `private` | `undeclared`), `doc` (đoạn đầu `//!` của tệp gốc, rỗng nếu thiếu), `doc_items` (list str: danh sách liền sau đoạn đầu khi đoạn đầu kết thúc bằng `:`, ngược lại rỗng), `root` (tệp gốc), `files[]` `{path, class, doc, doc_items, declared}`, `file_groups[]` `{title, files (list str)}` (rỗng nếu module không có bảng nhóm; không gồm tệp gốc), `api[]` `{kind, name, path, line, class, vis}`, `methods[]` `{impl (inherent | trait), type, trait (str | null), path, line, class, methods[] {name, line, class, vis}}`, `reexported_at_crate_root` (list str), `depends_on`, `used_by` (list str), `tests` `{unit (int), integration[] {file, tests, match (name | import)}}`.
- `shaders[]`: `path` (tệp `.wgsl` dưới `src/`), `doc` (đoạn đầu chú thích `//` đầu tệp), `entry_points[]` `{stage (vertex | fragment | compute), name, line}`, `used_by[]` `{path, line, module, item, class}` (mỗi `include_str!` trỏ tới tệp; `item`: `fn`/`const` bao quanh, kèm `Type::` trong `impl`, rỗng nếu không thấy).
- `class`: `production` | `test-only` | `experimental`. Bỏ hay đổi kiểu một khoá thì tăng `schema_version`; thêm khoá thì không (người đọc bỏ qua khoá không biết).

## Mục lục

Tra cứu theo tên (thứ tự chữ cái):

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
- [`time`](#time): `pub mod`

## Thiếu tài liệu module

Tệp được kiểm: mọi tệp của các module dưới `src/`. Ngoại lệ (không kiểm): tệp tên `tests.rs` (test đơn vị; `//!` là quy ước, không bị lint ép, xem CLAUDE.md) và tệp ngoài `src/` nạp bằng `#[path]`.

Không thiếu `//!` trong các tệp được kiểm.

## damage

- Hiển thị: `mod` (nội bộ)
- Trách nhiệm: Damage phía CPU (ADR 0017 QĐ-8, QĐ-10; WP E-D1, E-D2): biên pixel của quad đã phát, bản ghi khung trước, diff theo segment, các điều kiện rơi về toàn khung và gộp vùng ([`merge`]).
- Tệp:
  - `src/damage.rs`: (gốc module, mô tả ở trên)
  - `src/damage/merge.rs`: Gộp vùng damage (ADR 0017 QĐ-8 "Gộp vùng"; WP E-D2): biến danh sách hình chữ nhật hỏng (pixel vật lý, đã là cũ ∪ mới) thành nhiều nhất K hình. Chỉ phía CPU, không đổi cách vẽ.
  - `src/damage/merge/tests.rs` (test-only): (test đơn vị)
  - `src/damage/model.rs` (test-only): Cảnh ngẫu nhiên có thể đột biến cho test damage (chỉ test): PRNG tự viết (splitmix64, hạt cố định), cây lệnh gồm hình, chữ, viewport, nhóm clip và segment lồng; mỗi segment giữ `Arc<DisplayList>` của lần dựng trước cho tới khi nhánh của nó bị sửa, nên khung sau dùng lại đúng con trỏ như lớp UI có cache (U-P1). Dùng chung cho mô hình CPU (`gpu/damage_tests.rs`) và test GPU (`offscreen.rs`).
  - `src/damage/tests.rs` (test-only): (test đơn vị)
- API (mục `pub` cấp tệp gốc `src/damage.rs`):
  - struct: `Damage` [L255](../crates/macon-engine/src/damage.rs#L255), `DamageTracker` [L419](../crates/macon-engine/src/damage.rs#L419), `FrameEnv` [L215](../crates/macon-engine/src/damage.rs#L215), `FrameEvents` [L246](../crates/macon-engine/src/damage.rs#L246), `PixelBox` [L57](../crates/macon-engine/src/damage.rs#L57)
  - enum: `FullReason` [L190](../crates/macon-engine/src/damage.rs#L190), `Mutation` [L1273](../crates/macon-engine/src/damage.rs#L1273) (test-only)
  - fn: `add_glyph_ink` [L167](../crates/macon-engine/src/damage.rs#L167), `quad_box` [L145](../crates/macon-engine/src/damage.rs#L145), `rect_raster_quad` [L177](../crates/macon-engine/src/damage.rs#L177), `union_area` [L1205](../crates/macon-engine/src/damage.rs#L1205), `union_opt` [L122](../crates/macon-engine/src/damage.rs#L122)
  - const: `RECT_AA_PX` [L136](../crates/macon-engine/src/damage.rs#L136)
  - mod: `merge` [L1315](../crates/macon-engine/src/damage.rs#L1315), `model` [L1317](../crates/macon-engine/src/damage.rs#L1317) (test-only), `stack_probe` [L923](../crates/macon-engine/src/damage.rs#L923) (test-only)
- Phương thức (`impl Type`):
  - `PixelBox` (`src/damage.rs:64`): `new` L74, `full` L83, `intersect` L88, `union` L98, `area` L108, `contains` L116 (test-only)
  - `FrameEnv` (`src/damage.rs:223`): `new` L224
  - `DamageTracker` (`src/damage.rs:453`): `begin` L457, `enter` L484, `leaf` L664, `clip_group` L674, `leave` L681, `forget` L723, `finish` L738, `recorded` L877 (test-only)
- `impl Trait for Type`:
  - `Default for MergeConfig` (`src/damage/merge.rs:75`): `default`
- Phụ thuộc: `display_list`, `geometry`
- Được dùng bởi: `gpu`
- Test đơn vị trong module (`#[test]`): 17
- Test tích hợp (`tests/`): (không có tệp ghép theo tên hay import)

## display_list

- Hiển thị: `pub mod`
- Trách nhiệm: Display list: dữ liệu thuần mô tả những gì cần vẽ, theo đơn vị logic (dp).
- Tệp:
  - `src/display_list.rs`: (gốc module, mô tả ở trên)
  - `src/display_list/layer.rs`: Lớp (`Primitive::Layer`, WP-LAYER, ADR 0019 QĐ-3): một nhóm lệnh vẽ vào target tạm rồi ghép một lần với opacity nhóm và hình tuỳ chọn. Bước b2 (`changes/WP-LAYER.md` 3.3) chỉ có mô hình dữ liệu: độ sâu lớp (`MAX_LAYER_DEPTH`, `DisplayList::layer_depth`), số lớp (`DisplayList::layer_count`) và các nhánh `Layer` của display list. Bộ vẽ CHƯA vẽ lớp: lớp bị bỏ qua cả khối (chỉ test đếm, `Gpu::layers_not_drawn`); b4 thay bằng bộ đếm 3.13.
  - `src/display_list/layer_tests.rs` (test-only): Test của WP-LAYER b2 (`changes/WP-LAYER.md` 3.3, hàng b2 của mục 5): mô hình dữ liệu của lớp trong display list. ADR 0019 X1 phần opacity; X2 trừ các ca lỗi của `with_effects` (hoãn sang WP-BLUR, Q-L3): độ sâu lớp xuyên `Clip`, `Segment`, `Viewport` (gồm `ViewportPrimitive::content` gán thẳng), độ sâu clip xuyên `Layer`, trần lồng chung có định danh hai đầu, ca stack 10 000 tầng trên luồng 1 MiB, ca vượt trần lớp, mô hình tham chiếu không kẹp mở rộng thêm nút lớp, và các đột biến `DEPTH_MUTATION` của X2; cộng `layer_count` (3.3). Phần "vẽ" của X2 (ca stack vẽ, `nested_too_deep` khi vẽ) chờ bộ vẽ có lớp (b4, b6): ở b2 bộ vẽ bỏ qua cả lớp.
- API (mục `pub` cấp tệp gốc `src/display_list.rs`):
  - struct: `Border` [L86](../crates/macon-engine/src/display_list.rs#L86), `ClipGroup` [L537](../crates/macon-engine/src/display_list.rs#L537), `DisplayList` [L842](../crates/macon-engine/src/display_list.rs#L842), `PathPrimitive` [L352](../crates/macon-engine/src/display_list.rs#L352), `RectPrimitive` [L146](../crates/macon-engine/src/display_list.rs#L146), `SegmentKey` [L592](../crates/macon-engine/src/display_list.rs#L592), `SegmentPrimitive` [L646](../crates/macon-engine/src/display_list.rs#L646), `TextPrimitive` [L424](../crates/macon-engine/src/display_list.rs#L424), `ViewportPrimitive` [L474](../crates/macon-engine/src/display_list.rs#L474)
  - enum: `ClipShape` [L520](../crates/macon-engine/src/display_list.rs#L520), `Primitive` [L718](../crates/macon-engine/src/display_list.rs#L718)
  - const: `MAX_CLIP_DEPTH` [L42](../crates/macon-engine/src/display_list.rs#L42), `MAX_SEGMENT_DEPTH` [L81](../crates/macon-engine/src/display_list.rs#L81)
- Phương thức (`impl Type`):
  - `RectPrimitive` (`src/display_list.rs:171`): `new` L173, `with_paint` L211, `with_shadow` L240, `with_inner_shadow` L248, `rounded` L255, `bordered` L262, `effective_corner_radius` L273, `effective_border_width` L278
  - `PathPrimitive` (`src/display_list.rs:367`): `fill` L369, `stroke` L374, `with_paint` L391, `with_offset` L404
  - `TextPrimitive` (`src/display_list.rs:439`): `new` L441, `with_spans` L453
  - `ViewportPrimitive` (`src/display_list.rs:483`): `new` L485
  - `ClipGroup` (`src/display_list.rs:544`): `new` L549, `shape` L578, `content` L583
  - `SegmentPrimitive` (`src/display_list.rs:654`): `new` L657, `key` L668, `content` L673
  - `DisplayList` (`src/display_list.rs:943`): `new` L945, `push` L954, `push_rect` L980, `push_text` L985, `push_path` L990, `push_viewport` L995, `push_clip` L1000, `push_segment` L1005, `depth` L1016, `iter` L1100, `iter_flat` L1146, `len` L1178, `is_empty` L1183, `clear` L1188
- `impl Trait for Type`:
  - `PartialEq for SegmentPrimitive` (`src/display_list.rs:678`): `eq`
  - `Drop for DisplayList` (`src/display_list.rs:857`): `drop`
  - `PartialEq for DisplayList` (`src/display_list.rs:882`): `eq`
  - `Iterator for FlatIter` (`src/display_list.rs:1242`): `next`
  - `PartialEq for LayerPrimitive` (`src/display_list/layer.rs:183`): `eq`
- Phụ thuộc: `error`, `geometry`, `graphics`, `text`
- Được dùng bởi: `damage`, `gpu`, `offscreen`, `runtime`
- Test đơn vị trong module (`#[test]`): 40
- Test tích hợp (`tests/`):
  - `alpha_pixels.rs` (theo import; 11 test)
  - `budget.rs` (theo import; 10 test)
  - `budget_final.rs` (theo import; 4 test)
  - `budget_peak.rs` (theo import; 1 test)
  - `budget_slots.rs` (theo import; 1 test)
  - `budget_total.rs` (theo import; 3 test)
  - `clip.rs` (theo import; 11 test)
  - `hardening_repro.rs` (theo import; 16 test)
  - `hardening_repro2.rs` (theo import; 10 test)
  - `headless.rs` (theo import; 8 test)
  - `lifecycle.rs` (theo import; 5 test)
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
- API (mục `pub` cấp tệp gốc `src/error.rs`):
  - enum: `Error` [L40](../crates/macon-engine/src/error.rs#L40)
- Re-export ở lib.rs: `Error`
- `impl Trait for Type`:
  - `fmt::Display for Error` (`src/error.rs:79`): `fmt`
  - `std::error::Error for Error` (`src/error.rs:103`): (không có `fn`)
- Phụ thuộc: (không module nào trong crate)
- Được dùng bởi: `display_list`, `gpu`, `graphics`, `headless`, `offscreen`, `platform`, `resource`, `runtime`, `text`
- Test đơn vị trong module (`#[test]`): 2
- Test tích hợp (`tests/`):
  - `alpha_pixels.rs` (theo import; 11 test)
  - `budget.rs` (theo import; 10 test)
  - `budget_final.rs` (theo import; 4 test)
  - `budget_peak.rs` (theo import; 1 test)
  - `budget_total.rs` (theo import; 3 test)
  - `font_resolution.rs` (theo import; 24 test)
  - `hardening_repro.rs` (theo import; 16 test)
  - `headless.rs` (theo import; 8 test)
  - `headless_clipboard.rs` (theo import; 7 test)
  - `headless_script.rs` (theo import; 9 test)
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
- API (mục `pub` cấp tệp gốc `src/geometry.rs`):
  - struct: `Color` [L61](../crates/macon-engine/src/geometry.rs#L61), `Point` [L5](../crates/macon-engine/src/geometry.rs#L5), `Rect` [L23](../crates/macon-engine/src/geometry.rs#L23), `Size` [L14](../crates/macon-engine/src/geometry.rs#L14)
- Phương thức (`impl Type`):
  - `Point` (`src/geometry.rs:30`): `new` L32
  - `Size` (`src/geometry.rs:37`): `new` L39
  - `Rect` (`src/geometry.rs:44`): `new` L46, `contains` L51
  - `Color` (`src/geometry.rs:72`): `new` L79, `rgb` L84
- Phụ thuộc: (không module nào trong crate)
- Được dùng bởi: `damage`, `display_list`, `gpu`, `graphics`, `headless`, `offscreen`, `platform`, `runtime`, `text`
- Test đơn vị trong module (`#[test]`): 2
- Test tích hợp (`tests/`):
  - `alpha_pixels.rs` (theo import; 11 test)
  - `api_hygiene.rs` (theo import; 18 test)
  - `budget.rs` (theo import; 10 test)
  - `budget_final.rs` (theo import; 4 test)
  - `budget_peak.rs` (theo import; 1 test)
  - `budget_slots.rs` (theo import; 1 test)
  - `budget_total.rs` (theo import; 3 test)
  - `clip.rs` (theo import; 11 test)
  - `font_resolution.rs` (theo import; 24 test)
  - `hardening_repro.rs` (theo import; 16 test)
  - `hardening_repro2.rs` (theo import; 10 test)
  - `headless.rs` (theo import; 8 test)
  - `headless_clipboard.rs` (theo import; 7 test)
  - `headless_script.rs` (theo import; 9 test)
  - `lifecycle.rs` (theo import; 5 test)
  - `limits.rs` (theo import; 6 test)
  - `offscreen.rs` (theo import; 30 test)
  - `qa_p5_budget.rs` (theo import; 4 test)
  - `resource_snapshot.rs` (theo import; 3 test)
  - `text_bidi.rs` (theo import; 12 test)
  - `text_bidi_marks.rs` (theo import; 4 test)
  - `text_caret.rs` (theo import; 15 test)
  - `text_color.rs` (theo import; 18 test)
  - `text_layout.rs` (theo import; 12 test)
  - `text_line_breaks.rs` (theo import; 6 test)
  - `text_rtl_golden.rs` (theo import; 2 test)
  - `text_scripts.rs` (theo import; 7 test)
  - `text_spans_render.rs` (theo import; 1 test)
  - `viewport_text.rs` (theo import; 4 test)

## gpu

- Hiển thị: `mod` (nội bộ)
- Trách nhiệm: Toàn bộ phần GPU của engine (wgpu), chia theo trách nhiệm:
  - `context`: thiết bị, hàng đợi và trạng thái riêng của một bộ vẽ (`Gpu`); `draw`: dựng và submit một lớp.
  - `surface`: bề mặt cửa sổ (`Renderer`); `recovery`: phản ứng khi mất khung; `frame`: kết quả một khung; `unpremultiply`: pass cuối chia alpha cho bề mặt `PostMultiplied`.
  - `scope`: error scope đồng bộ (hết bộ nhớ, validation) quanh một khung.
  - `pipeline`, `batch`, `instance`, `target`, `clip`: pipeline dùng chung, gộp lượt vẽ, mã hoá instance, kích thước đích, vùng clip (scissor).
  - `paint`: buffer paint của gradient (mã hoá, dedupe trong lớp, trần stop của khung, lý do lùi).
  - `image` (WP-IMG i1, thuần CPU, chưa nối vào bộ vẽ): đặt quad ảnh, kẹp vùng nguồn, toạ độ texel, instance.
  - `path`: phần CPU của bộ vẽ path (cache lưới, tolerance, cull, ngân sách tessellation của khung, ghi đỉnh và chỉ số).
  - `shadow`: bóng giải tích của hình chữ nhật (quy về pixel, điều kiện bỏ, instance của `shadow.wgsl`).
  - `effect_bounds`: biên cộng dồn của chuỗi hiệu ứng (`effect_chain_bounds`, ADR 0019 QĐ-12), nguồn duy nhất của lề hiệu ứng: quad bóng của hình và lề `Blur`/`DropShadow` của lớp. `blur_plan` (WP-BLUR bl2, thuần CPU, chưa nối vào bộ vẽ): σ px, bậc hạ mẫu, nhân Gaussian, tầm theo bậc và `reach`.
  - `text_render`, `timer`: atlas glyph, đo thời gian GPU đồng bộ (benchmark offscreen); `frame_timer`: vòng timestamp không chặn của profiler (ADR 0017 QĐ-15).
  - `textures`: kho texture của ứng dụng (ADR 0013), byte qua sổ của chính kho.
  - `retained`: render target bền vững `R` (ADR 0017 QĐ-9, E-D3): máy trạng thái thuần (`retained::policy`), texture và cache `macon.scene_target` trong sổ cái bộ nhớ; `admit`: phép nhận chỗ duy nhất của bộ vẽ (thả `R` trước khi tạo tài nguyên hay bỏ primitive).
  - `plan`, `targets` (WP-RT1): kế hoạch khung kiểm trên CPU trước khi encode (`FramePlan`, luật K1–K13) và pool target (`TargetPool`: texture viewport, attachment nhiều mẫu, pipeline ghép) dựng trên sổ thuần CPU `targets::book`.
  - `samples` (WP-MSAA b4): chọn số mẫu của khung theo ngân sách (nhánh N1–N4, thuần CPU) và thời gian chờ sau khi cấp attachment lỗi.
  - `layer_bounds`, `layer_decide` (WP-LAYER b3, thuần CPU, chưa nối vào bộ vẽ): lượt biên nội dung của một lớp (`content_bounds`) và bảng quyết định D-L (`decide`); `layer_plan_tests` (chỉ test): cây target hậu tố của kế hoạch so với mô hình CPU độc lập và số đo lượt biên.
  - `lock`: khoá toàn cục tuần tự hoá vòng đời device (offscreen và test đơn vị tạo device).
  - `limits_probe` (chỉ test): ĐO-WEBGPU, nhu cầu storage buffer của gradient so với `Limits::default()`.
  - `msaa_probe_tests` (chỉ test, WP-MSAA b0): dò khả năng 4 mẫu của adapter bằng wgpu thuần (định dạng, vị trí mẫu, resolve sRGB, scissor), nạp phép dò scissor dùng chung ở `tests/common/scissor_probe.rs`.
  - `damage_tests` (chỉ test): mô hình CPU tham chiếu của damage, đi cùng đường hình học với `draw`.
  - `format_tests` (chỉ test, WP-MSAA b1): trần cứng với đích 8 byte mỗi pixel (`Rgba16Float`), byte theo định dạng thật.
  - `frame_fault` (chỉ test, issue #202): lỗi GPU tiêm vào từng chặng của một lượt vẽ.
  - `pipeline_tests` (chỉ test, WP-MSAA b2): bảng pipeline theo số mẫu (`PerSamples`) và số pipeline bộ vẽ tạo ở cấu hình `Off`.
  - `window_fault_tests` (chỉ test): khung cửa sổ gặp lỗi GPU báo đúng loại và không làm hỏng các khung sau.
  - `window_msaa_tests` (chỉ test, WP-MSAA b7): đường cửa sổ ở `Msaa::X4` không cần cửa sổ thật: khả năng 4 mẫu của định dạng bề mặt thật, attachment tạo trong khung lỗi, bề mặt `PostMultiplied` (ảnh so với `Off`, đích trung gian và attachment rảnh).
  - `window_texture_tests` (chỉ test, WP-T3): kho texture trên đường cửa sổ: đầu lần thử vẽ (phân giải rồi lấy damage).
- Tệp theo nhóm chức năng (bảng `FILE_GROUPS` của `tools/generate_codemap.py`):
  - `src/gpu/mod.rs`: (gốc module, mô tả ở trên)
  - Ngữ cảnh thiết bị, khoá vòng đời, error scope:
    - `src/gpu/context.rs`: Ngữ cảnh GPU: thiết bị, hàng đợi, pipeline hình và trạng thái riêng của một bộ vẽ (atlas chữ, pool target, kế toán ngân sách, chẩn đoán). Việc vẽ nằm ở `draw.rs`, bề mặt cửa sổ ở `surface.rs`.
    - `src/gpu/lock.rs`: Khóa toàn cục tuần tự hoá vòng đời GPU (tạo/dùng/huỷ device) trong một tiến trình.
    - `src/gpu/scope.rs`: Error scope đồng bộ quanh MỘT khung: gom lỗi hết bộ nhớ và lỗi validation của mọi lệnh GPU chạy trong closure (cấu hình lại bề mặt, lấy texture, cấp phát, vẽ), để báo đúng khung thay vì chỉ in ra stderr.
  - Bề mặt cửa sổ và kết quả khung:
    - `src/gpu/frame.rs`: Kết quả của MỘT khung vẽ, thống nhất cho đường cửa sổ và đường offscreen. Chỉ chứa phép ánh xạ thuần (không gọi GPU) để test trực tiếp; nơi vẽ ở `gpu/surface.rs` và `offscreen.rs`.
    - `src/gpu/recovery.rs`: Phục hồi khi không lấy được khung từ bề mặt, và giới hạn vẽ lại (bề mặt, atlas glyph).
    - `src/gpu/surface.rs`: Bề mặt cửa sổ wgpu: khởi tạo, cấu hình lại khi resize hoặc mất bề mặt, present.
    - `src/gpu/unpremultiply.rs`: Đầu ra cho bề mặt `PostMultiplied` (ADR 0015 QĐ-8, "Surface — alpha mode"): trình ghép tự nhân alpha nên bề mặt phải chứa alpha THẲNG, còn mọi pipeline ghi premultiplied tuyến tính. Khung được vẽ vào một đích trung gian cỡ bề mặt, cùng định dạng (pipeline dựng cho định dạng đó), rồi pass cuối (`unpremultiply.wgsl`) chia RGB cho alpha trong không gian tuyến tính khi chép lên bề mặt. Chỉ bề mặt `PostMultiplied` dùng module này; mode khác vẽ thẳng lên bề mặt như trước.
  - Dựng một khung: instance, lượt vẽ, clip, kích thước đích:
    - `src/gpu/batch.rs`: Gộp lệnh vẽ liên tiếp cùng loại thành lượt vẽ (giữ thứ tự lớp) và chia instance thành các buffer không vượt giới hạn của device.
    - `src/gpu/clip.rs`: Vùng clip theo pixel vật lý cho scissor (E5.1).
    - `src/gpu/draw.rs`: Vẽ một khung: dựng instance từ display list (hình, chữ, viewport lồng nhau), gộp lượt vẽ, dựng và kiểm kế hoạch khung (`FramePlan`, WP-RT1), ghi buffer và encode mọi pass vào một encoder, submit một lần. Dùng chung cho bề mặt cửa sổ và vẽ offscreen.
    - `src/gpu/image.rs`: Quad ảnh, thuần CPU (WP-IMG i1, `changes/WP-IMG.md` 4.1): đặt đích trên lưới pixel, cắt theo clip, kẹp vùng nguồn và dựng instance cho shader.
    - `src/gpu/image/tests.rs` (test-only): (test đơn vị)
    - `src/gpu/instance.rs`: Dữ liệu gửi lên GPU: đổi màu sRGB sang tuyến tính và mã hoá instance (16 f32) của hình chữ nhật.
    - `src/gpu/target.rs`: Kích thước đích vẽ theo pixel vật lý: đổi từ dp (một lần), kiểm giới hạn texture, đặt viewport.
  - Kế hoạch khung (`FramePlan`):
    - `src/gpu/plan.rs`: Kế hoạch khung (ADR 0015 QĐ-7, WP-RT1 3.1 và 3.3): danh sách pass dựng trên CPU, kiểm trước khi encode (luật K1–K11 và K13 của WP-MSAA 3.4; K12 ở `declare`), khoảng sống và đỉnh byte của target tạm, và máy trạng thái một lần thử (bảng 4.3).
    - `src/gpu/plan/tests.rs` (test-only): (test đơn vị)
  - Pipeline:
    - `src/gpu/pipeline.rs`: Pipeline render dùng chung: hình chữ nhật (màu đặc, và gradient với pipeline riêng), bóng giải tích (pipeline riêng), path (lưới tam giác, WP-PATH) và quad có texture (atlas glyph, viewport). Mỗi hàm `create_*_pipeline` nhận số mẫu của đích (WP-MSAA 3.8); chủ của pipeline giữ các biến thể trong một bảng [`PerSamples`].
    - `src/gpu/pipeline_tests.rs` (test-only): Pipeline vẽ theo số mẫu (WP-MSAA b2, mục 3.8): bảng `PerSamples` tạo mỗi biến thể (1 hoặc 4 mẫu) đúng một lần và chỉ khi được hỏi; bộ vẽ ở cấu hình `Msaa::Off` chỉ tạo biến thể 1 mẫu, mỗi loại một lần. Số pipeline đếm bằng bộ đếm chỉ có ở bản test của `gpu::pipeline` (`created_pipelines`): mỗi lời gọi `create_render_pipeline` của các hàm `create_*_pipeline` cộng một, theo số mẫu. Mỗi hàm `create_*_pipeline` dựng được pipeline dùng trong pass có đúng số mẫu được hỏi (đường vẽ 4 mẫu: `offscreen::msaa_tests`, b3).
  - Gradient và bóng:
    - `src/gpu/paint.rs`: Buffer paint của gradient (WP-GRAD): mã hoá gradient của hình chữ nhật thành mảng `u32` mà fragment shader `paint_rect.wgsl` đọc (storage buffer chỉ đọc), dedupe trong một lớp, trần stop của khung và lý do lùi.
    - `src/gpu/shadow.rs`: Bóng giải tích của hình chữ nhật (WP-SHADOW; ADR 0019 QĐ-2, mục 4.2): quy bóng về pixel vật lý của lớp, điều kiện bỏ và mã hoá instance cho `shadow.wgsl`. Biên (quad bóng `⌈3σ⌉ + 1` px, culling, damage) tính ở hàm chung `effect_chain_bounds` của `gpu/effect_bounds.rs` (ADR 0019 QĐ-12; chuyển sang ở WP-BLUR bl2).
    - `src/gpu/shadow/model.rs` (test-only): Mô hình CPU của `fs_shadow` (chỉ test): cùng thuật toán, cùng phép và cùng thứ tự với `shadow.wgsl`, viết một lần, chạy bằng `f32` (mô hình của shader, đọc đúng instance do bộ mã hoá sinh, `n = SEGMENTS`) và bằng `f64` (mô hình của thuật toán, số đoạn `n` là tham số; `n` rất lớn thì gần tích phân đúng).
    - `src/gpu/shadow/tests.rs` (test-only): (test đơn vị)
  - Path:
    - `src/gpu/path.rs`: Bộ vẽ path, phần CPU (WP-PATH b2, nối vào `draw.rs` ở b3): khoá cache, cache lưới qua khung có ghim tập đang dùng, tolerance hiệu lực, cull, ngân sách công tessellation của khung (hoãn path), van redraw tự xin cho path hoãn, ghi đỉnh NDC/chỉ số đã cộng gốc, và liên kết của cache với sổ bộ nhớ (mức áp lực, byte ghi nhận).
  - Chữ (atlas glyph):
    - `src/gpu/text_render.rs`: Vẽ chữ: atlas glyph R8 (xếp theo kệ) + pipeline quad có mặt nạ alpha, và atlas RGBA8 (tạo lười, tính vào ngân sách) cho glyph màu (emoji bitmap, COLR v0).
  - Pool target và MSAA:
    - `src/gpu/format_tests.rs` (test-only): Test GPU của byte theo định dạng thật (WP-MSAA b1, mục 7.1): bộ vẽ dựng thẳng bằng `Gpu::new` với đích `Rgba16Float` (8 byte mỗi pixel). Đích offscreen công khai luôn `Rgba8UnormSrgb` và chưa có máy nào cho surface 8 B/px (mục 9.3), nên đây là chỗ duy nhất kiểm trần cứng với đích rộng.
    - `src/gpu/msaa_probe_tests.rs` (test-only): WP-MSAA b0 (chỉ test; `changes/WP-MSAA.md` 3.9, mục 5): dò khả năng 4 mẫu của adapter bằng wgpu thuần, không gọi và không đổi mã sản phẩm. Mỗi phép dò chạy trên từng adapter mà bộ vẽ offscreen có thể chọn (cùng yêu cầu như `OffscreenRenderer::new`: `force_fallback_adapter` bật và tắt, bỏ trùng theo tên và backend) và in một dòng ổn định `MEASURED msaa-<phép dò> adapter="..." backend=...`, ghi thẳng vào stderr nên đọc được trong log CI cả khi không có `--nocapture` (lavapipe ở job `gpu-linux`, WARP ở job `check` Windows):
      - `msaa-format`: cờ khả năng của các định dạng; `Rgba8UnormSrgb` (đích offscreen, `offscreen.rs` `FORMAT`) và `Bgra8UnormSrgb` (định dạng sRGB thường gặp của surface) phải có `MULTISAMPLE_X4` và `MULTISAMPLE_RESOLVE` (WebGPU Core bảo đảm, 3.1); định dạng khác chỉ in.
      - `msaa-positions`: vị trí từng mẫu (đơn vị 1/16 pixel), so với bảng chuẩn (6, 2), (14, 6), (2, 10), (10, 14) (`graphics::golden_cpu::STANDARD_POSITIONS`). Lệch bảng chuẩn là phát hiện, chỉ in; mẫu không định vị được (ngoài pixel, không đơn điệu) là phép dò hỏng.
      - `msaa-resolve`: phủ 1/4..4/4 mẫu màu trắng trên nền đen; sRGB phải ra mức của tham chiếu CPU (`golden_cpu::resolve_levels`, trung bình tuyến tính: 137/188/225/255) ± 1, `Unorm` 64/128/191/255 ± 1.
      - `msaa-scissor`: phép dò ở `tests/common/scissor_probe.rs` (nạp bằng `#[path]`). `Clean` ⇒ in `PASS`; `KnownLeak` ⇒ in một dòng `SKIPPED-CAPABILITY: msaa-scissor-leak` kèm bốn bằng chứng của 3.9, test vẫn xanh; `Other` ⇒ đỏ.
      - `msaa-edges` (b8, 6.3): nửa mặt phẳng và tam giác ngẫu nhiên (hạt giống cố định) vẽ ở 4 mẫu, so từng pixel với tham chiếu CPU của cạnh (`golden_cpu::edge_image`), dung sai 1/255. Adapter có vị trí mẫu khác bảng chuẩn thì đỏ: tham chiếu không áp được ở đó (b0 đo: llvmpipe LLVM 15 và 22, WARP đều đúng bảng).
    - `src/gpu/samples.rs`: Chọn số mẫu của khung theo ngân sách (WP-MSAA b4, `changes/WP-MSAA.md` 3.5): phần thuần CPU, không `wgpu`, chỉ đọc sổ của pool và [`Accounting`]. Hành động theo kết quả (thả ô, thả `R`, cấp attachment, đếm hạ mẫu) ở `draw.rs` (`Gpu::grant_attachments`).
    - `src/gpu/samples/tests.rs` (test-only): (test đơn vị)
    - `src/gpu/targets.rs`: Pool target của bộ vẽ (ADR 0015 QĐ-7, WP-RT1 3.2): `TargetPool` giữ texture, view và bind group của từng ô cùng pipeline ghép viewport; sổ thuần CPU (`book`) quyết ô nào được cấp, giữ hay thả. Thay `ViewportPool` (RT1-b bước b2). Từ bước b4, render target bền vững `R` cũng là một ô của pool: ô bền `TargetOwner::Scene` (3.9), do `Retained` quyết sống chết; pool giữ texture của nó và đếm byte của nó đúng một lần (B-1).
    - `src/gpu/targets/book.rs`: Sổ của pool target (WP-RT1 3.2, bảng trạng thái 4.2): phần thuần CPU của `TargetPool`.
    - `src/gpu/targets/tests.rs` (test-only): (test đơn vị)
    - `src/gpu/window_msaa_tests.rs` (test-only): Đường cửa sổ ở `Msaa::X4` (WP-MSAA b7), kiểm không cần cửa sổ thật: home1 và CI không có màn hình, nên mọi test ở đây gọi đúng các hàm mà `Renderer` gọi, trên adapter phần mềm và texture đại diện cho bề mặt.
    - `tests/common/scissor_probe.rs` (test-only): Phép dò adapter bằng wgpu thuần cho WP-MSAA (b0, `changes/WP-MSAA.md` 3.9): vẽ vài cảnh nhỏ ở 1 và 4 mẫu, đọc ảnh đã resolve về và phân loại scissor 4 mẫu thành `Clean` (sạch), `KnownLeak` (lọt đúng một hàng trên và một cột trái, như llvmpipe ở mục 2.4) hoặc `Other` (mọi sai khác còn lại).
  - Render target bền vững `R` và phép nhận chỗ:
    - `src/gpu/admit.rs`: Phép nhận chỗ duy nhất của bộ vẽ (bất biến "thả `R` trước" của E-D3; Codex ed3a-r1 #1, #2).
    - `src/gpu/admit/attachment_tests.rs` (test-only): Test CPU của ô rảnh trong phép nhận chỗ (WP-MSAA b4, `changes/WP-MSAA.md` 3.5): attachment nhiều mẫu rảnh của khung trước, rồi ô rảnh khác, bị thả trước `R`, chỉ khi thiếu chỗ GPU, và chỗ được tính lại trước khi bỏ bước hay cắt chữ.
    - `src/gpu/admit/tests.rs` (test-only): (test đơn vị)
    - `src/gpu/retained.rs`: Render target bền vững `R` của một bộ vẽ (ADR 0017 QĐ-9, QĐ-9.1, QĐ-9.2; ADR 0015 QĐ-9; WP E-D3a).
    - `src/gpu/retained/policy.rs`: Máy trạng thái của render target bền vững `R` và bộ chọn đường vẽ (ADR 0017 QĐ-9.1, QĐ-9.2; E-D3).
    - `src/gpu/retained/tests.rs` (test-only): (test đơn vị)
  - Lớp (WP-LAYER, thuần CPU, chưa nối vào bộ vẽ):
    - `src/gpu/layer_bounds.rs`: Lượt biên của lớp (WP-LAYER 3.6, C-L9): biên nội dung bảo thủ của một display list, tính trên CPU trước khi dựng instance hay cấp target, cùng hộp pixel và lớp của hình lớp. Kết quả là [`ContentBounds`] của bảng D-L (`gpu/layer_decide.rs`): `E_p` (biên đã chứng minh), `E_t` (ước lượng chữ) và cờ có chữ.
    - `src/gpu/layer_decide.rs`: Quyết định cho mỗi lớp lúc vẽ (WP-LAYER 3.4, bảng D-L): kiểu kết quả của lượt biên ([`ContentBounds`], tính ở `gpu/layer_bounds.rs`), mực sau dựng ([`Ink`]), dữ kiện của một lớp ([`LayerFacts`]) và hàm thuần [`decide`].
    - `src/gpu/layer_decide/tests.rs` (test-only): (test đơn vị)
    - `src/gpu/layer_plan_tests.rs` (test-only): Test CPU của WP-LAYER b3 (6.4 CPU, 3.5, 3.6, 2.3): cây target hậu tố của kế hoạch khung so với một mô hình độc lập, lượt biên so với mực của từng lá, và số đo lượt biên trên S20.
  - Hiệu ứng (WP-BLUR: biên bóng của hình đã nối vào bộ vẽ; blur trên lớp thuần CPU, chờ tích hợp):
    - `src/gpu/blur_plan.rs`: Hằng và hàm thuần của làm mờ trên lớp (WP-BLUR bước bl2, `changes/WP-BLUR.md` mục 3.3; ADR 0019 QĐ-6, QĐ-8, QĐ-12): σ ở pixel vật lý, bậc hạ mẫu `d_σ`, bán kính nhân `K`, trọng số Gaussian, tầm theo bậc và `reach`. Nguồn duy nhất của các số này cho biên (`gpu/effect_bounds.rs`), kế hoạch khung và shader của các bước sau.
    - `src/gpu/blur_plan/footprint.rs` (test-only): Mô hình vết lấy mẫu một trục của cài đặt làm mờ (chỉ test; bản Rust của `footprint`/`extents` ở phụ lục A.1 của `changes/WP-BLUR.md`), số học hữu tỉ chính xác trên số nguyên, viết từ văn bản kế hoạch, không gọi hàm nào của `blur_plan`.
    - `src/gpu/blur_plan/tests.rs` (test-only): (test đơn vị)
    - `src/gpu/effect_bounds.rs`: Biên cộng dồn của chuỗi hiệu ứng (ADR 0019 QĐ-12; WP-BLUR bước bl2, `changes/WP-BLUR.md` mục 3.4): hàm DUY NHẤT [`effect_chain_bounds`] tính lề của mọi bước hiệu ứng, gồm bóng của `RectPrimitive` (quad bóng, culling, damage) và bộ lọc nội dung của lớp (`Blur`, `DropShadow`; lớp dùng từ bl4). Không chỗ nào khác được tự cộng `3σ`, `reach` hay `offset`.
    - `src/gpu/effect_bounds/tests.rs` (test-only): (test đơn vị)
  - Texture của ứng dụng:
    - `src/gpu/textures.rs`: Kho texture thật của một bộ vẽ (ADR 0013, ADR 0015 QĐ-3..QĐ-5): phần GPU (`wgpu::Texture`) của kho thuần CPU `graphics::texture::Textures`, byte qua sổ `ResourceLedger` của chính kho.
  - Đo thời gian GPU:
    - `src/gpu/frame_timer.rs`: Đo thời gian GPU mỗi lần thử khung KHÔNG CHẶN (ADR 0017 QĐ-15), dùng cho cả cửa sổ lẫn offscreen ở mức `ProfileLevel::GpuTimings`.
    - `src/gpu/timer.rs`: Đo thời gian GPU của các render pass bằng timestamp query. Chỉ để benchmark: mặc định tắt, và chỉ có khi adapter hỗ trợ `TIMESTAMP_QUERY`. Bật thì mỗi lần `render` chờ GPU xong để đọc số (offscreen vốn chờ lúc đọc ảnh về); đừng bật trong ứng dụng thật.
  - Mô hình và phép đo chỉ cho test:
    - `src/gpu/damage_tests.rs` (test-only): Mô hình CPU tham chiếu của damage (chỉ test; ADR 0017 QĐ-8, WP E-D1).
    - `src/gpu/frame_fault.rs` (test-only): Lỗi GPU tiêm vào một lượt vẽ (chỉ test, issue #202): làm hỏng đúng một chặng của khung mà không cần GPU hết bộ nhớ thật, tất định trên mọi adapter.
    - `src/gpu/limits_probe.rs` (test-only): ĐO-WEBGPU (ADR 0019 mục 8.1, chỉ test): nhu cầu storage buffer của gradient (WP-GRAD) có nằm trong `Limits::default()` của wgpu không, và giới hạn thật của adapter phần mềm.
    - `src/gpu/window_fault_tests.rs` (test-only): Đường cửa sổ khi một khung gặp lỗi GPU (`changes/WINDOW-STATE.md`): khung đó báo đúng loại kết quả, byte GPU đang giữ về giá trị trước khung, và MỌI khung sau vẽ đúng ảnh của bộ vẽ chưa gặp lỗi. Lỗi tiêm bằng `frame_fault`.
    - `src/gpu/window_texture_tests.rs` (test-only): Kho texture trên đường cửa sổ (`changes/WP-T3.md` mục 4.3), không cần cửa sổ: bộ vẽ dựng bằng `window_gpu` như `Renderer::new`, khung chạy các hàm mà `Renderer::render` gọi, lên texture đại diện cho bề mặt. Việc `render` gọi `Gpu::open_texture_attempt` đúng chỗ kiểm bằng quét nguồn.
- API (mục `pub` cấp tệp gốc `src/gpu/mod.rs`):
  - fn: `non_test_lines` [L145](../crates/macon-engine/src/gpu/mod.rs#L145) (test-only)
  - mod: `damage_tests` [L54](../crates/macon-engine/src/gpu/mod.rs#L54) (test-only), `frame_fault` [L61](../crates/macon-engine/src/gpu/mod.rs#L61) (test-only), `msaa_probe_tests` [L73](../crates/macon-engine/src/gpu/mod.rs#L73) (test-only)
  - `pub use`: `AdmitItem` [L99](../crates/macon-engine/src/gpu/mod.rs#L99), `FRAME_TESSELLATION_UNITS` [L118](../crates/macon-engine/src/gpu/mod.rs#L118), `Fault` [L158](../crates/macon-engine/src/gpu/mod.rs#L158) (test-only), `FaultPoint` [L158](../crates/macon-engine/src/gpu/mod.rs#L158) (test-only), `Gpu` [L104](../crates/macon-engine/src/gpu/mod.rs#L104), `MAX_CHAIN_RESTARTS` [L120](../crates/macon-engine/src/gpu/mod.rs#L120) (test-only), `MAX_FRAME_RETRIES` [L123](../crates/macon-engine/src/gpu/mod.rs#L123) (test-only), `MAX_PENDING_UPLOAD_BYTES` [L158](../crates/macon-engine/src/gpu/mod.rs#L158) (test-only), `MSAA_SAMPLES` [L139](../crates/macon-engine/src/gpu/mod.rs#L139) (test-only), `MUTATION` [L126](../crates/macon-engine/src/gpu/mod.rs#L126) (test-only), `Mutation` [L126](../crates/macon-engine/src/gpu/mod.rs#L126) (test-only), `PaintFallback` [L117](../crates/macon-engine/src/gpu/mod.rs#L117) (test-only), `PathCaps` [L126](../crates/macon-engine/src/gpu/mod.rs#L126) (test-only), `PathCounters` [L120](../crates/macon-engine/src/gpu/mod.rs#L120) (test-only), `PlanFault` [L106](../crates/macon-engine/src/gpu/mod.rs#L106) (test-only), `RETRY_AFTER_FRAMES` [L126](../crates/macon-engine/src/gpu/mod.rs#L126) (test-only), `Renderer` [L136](../crates/macon-engine/src/gpu/mod.rs#L136), `SCENE_TARGET_NAME` [L130](../crates/macon-engine/src/gpu/mod.rs#L130) (test-only), `TargetDesc` [L139](../crates/macon-engine/src/gpu/mod.rs#L139) (test-only), `TargetUsage` [L139](../crates/macon-engine/src/gpu/mod.rs#L139) (test-only), `admit_log` [L101](../crates/macon-engine/src/gpu/mod.rs#L101) (test-only), `admit_probe` [L103](../crates/macon-engine/src/gpu/mod.rs#L103) (test-only), `arm_fault` [L158](../crates/macon-engine/src/gpu/mod.rs#L158) (test-only), `checked_target_size` [L137](../crates/macon-engine/src/gpu/mod.rs#L137), `drawn_outcome` [L107](../crates/macon-engine/src/gpu/mod.rs#L107), `effective_tolerance` [L120](../crates/macon-engine/src/gpu/mod.rs#L120) (test-only), `lock_gpu` [L112](../crates/macon-engine/src/gpu/mod.rs#L112), `offscreen_result` [L107](../crates/macon-engine/src/gpu/mod.rs#L107), `presented_attempt_outcome` [L110](../crates/macon-engine/src/gpu/mod.rs#L110) (test-only), `recovery_after` [L123](../crates/macon-engine/src/gpu/mod.rs#L123) (test-only), `require_msaa` [L140](../crates/macon-engine/src/gpu/mod.rs#L140), `retained_mutated` [L126](../crates/macon-engine/src/gpu/mod.rs#L126) (test-only), `scene_drop_log` [L130](../crates/macon-engine/src/gpu/mod.rs#L130) (test-only), `scene_select_log` [L130](../crates/macon-engine/src/gpu/mod.rs#L130) (test-only), `set_destroy_hook` [L115](../crates/macon-engine/src/gpu/mod.rs#L115) (test-only), `set_lock_hook` [L115](../crates/macon-engine/src/gpu/mod.rs#L115) (test-only), `set_reserve_first` [L131](../crates/macon-engine/src/gpu/mod.rs#L131) (test-only), `set_test_blit_tint` [L106](../crates/macon-engine/src/gpu/mod.rs#L106) (test-only), `shadow_model` [L135](../crates/macon-engine/src/gpu/mod.rs#L135) (test-only), `surface_attempt_outcome` [L110](../crates/macon-engine/src/gpu/mod.rs#L110) (test-only), `surface_failure_outcome` [L110](../crates/macon-engine/src/gpu/mod.rs#L110) (test-only), `test_gpu` [L115](../crates/macon-engine/src/gpu/mod.rs#L115) (test-only), `test_watchdog` [L115](../crates/macon-engine/src/gpu/mod.rs#L115) (test-only), `write_mesh` [L120](../crates/macon-engine/src/gpu/mod.rs#L120) (test-only)
- Phương thức (`impl Type`):
  - `Admit` (`src/gpu/admit.rs:99`): `new` L101, `absent` L107, `reclaim` L132, `room` L165, `admit` L172
  - `BatchPlan` (`src/gpu/batch.rs:66`): `has_path` L68, `push` L72
  - `InstanceBuffers` (`src/gpu/batch.rs:175`): `create` L178, `draw` L203
  - `PixelRect` (`src/gpu/clip.rs:14`): `new` L16 (test-only), `full` L21, `from_clip` L32, `pixel_box` L50, `intersect` L60, `scissor` L69
  - `Gpu` (`src/gpu/context.rs:163`): `new` L166, `with_health` L182, `create_benchmark_timer` L258, `begin_attempt` L264, `times` L289, `legacy_timer` L295, `next_timed_pass` L302, `pass_timestamps` L315, `begin_plan` L327, `advance` L337, `open_frame` L350, `hold_frame` L365, `timer_mark` L371, `encode_in_frame` L377, `submit_frame` L393, `discard_frame` L423, `note_transient_peak` L460, `collect_legacy_timer` L466, `timed` L473, `end_attempt` L488, `attach_memory` L549, `scene_pool` L571, `fit_memory` L585, `fit_path_memory` L594, `memory_over_quota` L599, `idle_deadline` L605, `admit` L611, `scene_events` L629, `check_device` L641, `budget_key` L649, `holds_scene` L656, `scene_hold` L661, `finish_scene` L674, `finish_attachments` L687, `drop_frame_timer` L695, `distrust_frame_resources` L704, `release_idle_attachments` L717, `release_idle_viewports` L723, `gpu_bytes_held` L731, `held_without_scene` L739, `held_outside_pool` L745, `create_texture` L785, `update_texture` L795, `destroy_texture` L808, `reclaim_textures` L814, `texture_info` L819, `open_texture_attempt` L828, `settle_textures` L835, `next_texture_report` L841, `frame_timer_pairs` L847 (test-only), `has_scene_texture` L853 (test-only), `pool_held_and_quota` L860 (test-only), `pool_slots_scanned` L867 (test-only), `pool_bytes` L873 (test-only), `set_msaa` L886, `set_samples` L895 (test-only), `ensure_scene_pipelines` L900, `set_transient_attachments` L912 (test-only), `msaa_targets` L918 (test-only), `release_scene_while_pinned` L931 (test-only), `plan_retired` L948 (test-only), `damage_reused` L954 (test-only), `fill_glyph_atlas` L960 (test-only), `drop_mark` L973, `set_path_frame_budget` L988, `wants_path_frame` L993, `paint_fallbacks` L1000 (test-only), `shadow_pipeline_created` L1006 (test-only), `shadow_budget_fallbacks` L1014 (test-only), `path_counters` L1020 (test-only), `set_path_buffer_limit` L1027 (test-only), `set_paint_byte_cap` L1034 (test-only), `path_room_drops` L1040 (test-only), `four_sample_pipelines` L1047 (test-only), `layer_flags_capacity` L1065 (test-only), `path_pipeline_created` L1071 (test-only), `paint_pipeline_created` L1079 (test-only), `restore_diagnostics` L1087, `stats` L1101
  - `Gpu` (`src/gpu/draw.rs:297`) (test-only): `path_room_base` L300, `probe_path_room` L310, `probe_add_path` L342
  - `Gpu` (`src/gpu/draw.rs:510`): `draw` L514, `draw_frame` L540
  - `Insets` (`src/gpu/effect_bounds.rs:65`): `uniform` L70, `plus` L80, `swapped` L92, `grow` L102
  - `EffectStep` (`src/gpu/effect_bounds.rs:160`): `box_shadow_outer` L162, `insets` L171
  - `ShapeBounds` (`src/gpu/effect_bounds.rs:278`): `paint` L281
  - `GroupTimes` (`src/gpu/frame_timer.rs:66`): `total_ns` L68
  - `FrameTimer` (`src/gpu/frame_timer.rs:117`): `new` L119, `begin` L163, `next_pass` L182, `mark` L203, `rewind` L216, `writes` L226, `finish_recording` L239, `encode_resolve` L258, `after_submit` L266, `release` L294, `take_untimed` L299, `in_flight` L304, `harvest` L313
  - `ImageQuad` (`src/gpu/image.rs:44`): `place` L47, `instance` L62
  - `ContentBounds` (`src/gpu/layer_decide.rs:37`): `merge` L39
  - `OpacityClass` (`src/gpu/layer_decide.rs:62`): `of` L64
  - `LayerShapeBox` (`src/gpu/layer_decide.rs:94`): `class` L96, `pixel_box` L105
  - `LayerFacts` (`src/gpu/layer_decide.rs:144`): `geometry` L146, `effective_ink` L163
  - `PaintFallback` (`src/gpu/paint.rs:81`): `index` L83
  - `EncodedPaint` (`src/gpu/paint.rs:110`): `stop_count` L112, `bytes` L117, `flags` L122
  - `PaintLayer` (`src/gpu/paint.rs:281`): `find` L283, `push` L291, `len` L309, `push_record` L315
  - `PaintState` (`src/gpu/paint.rs:357`): `new` L358, `supported` L376, `storage` L383, `byte_cap` L388, `set_byte_cap` L398 (test-only), `begin_frame` L403, `record_fallback` L408, `fallbacks` L413, `ensure_pipeline` L419, `ensure_path_pipeline` L430, `pipeline` L441, `path_pipeline` L446, `layout` L451
  - `PathKey` (`src/gpu/path.rs:86`): `new` L89
  - `PathRequest` (`src/gpu/path.rs:138`): `new` L141 (test-only), `conservative_box` L175
  - `CachedMesh` (`src/gpu/path.rs:222`): `mesh` L224, `bounds` L229
  - `PathCache` (`src/gpu/path.rs:397`): `new` L399, `with_cap` L404, `begin_frame` L424, `screen` L442, `draw` L468 (test-only), `draw_screened` L481, `end_frame` L672, `set_pressure` L733, `bytes` L755, `entries` L760, `frame_keys` L766, `counters` L771
  - `RedrawValve` (`src/gpu/path.rs:860`): `frame` L863, `wants` L896
  - `PathState` (`src/gpu/path.rs:926`): `new` L928, `attach` L943, `detach` L949, `fit_memory` L956, `begin_frame` L981, `end_frame` L990, `submitted` L1002, `discarded` L1009
  - `PerSamples` (`src/gpu/pipeline.rs:34`): `ensure` L47, `get` L59
  - `PassGroup` (`src/gpu/plan.rs:78`): `index` L83
  - `NodeKind` (`src/gpu/plan.rs:147`): `target` L149, `group` L157
  - `Lifetimes` (`src/gpu/plan.rs:295`): `span` L299, `peak_bytes` L304
  - `FramePlan` (`src/gpu/plan.rs:319`): `new` L321, `limited` L327 (test-only), `declare` L337, `push` L358, `passes` L363, `passes_mut` L369 (test-only), `transients` L374, `viewport` L382 (test-only), `node` L402, `tree` L433, `draw_last_through` L502, `root_samples` L510, `root` L527, `validate` L580
  - `PlanPhase` (`src/gpu/plan.rs:897`): `step` L899
  - `Retained` (`src/gpu/retained.rs:93`): `new` L95, `set_enabled` L107, `enabled` L131, `state` L136, `bytes` L142, `counters` L146, `attach` L152, `detach` L161, `held_and_quota` L169, `over_quota` L175, `leave_ledger` L185, `event` L191, `fit_to_quota` L200, `frame_events` L217, `begin_frame` L246, `select` L259, `record` L295, `settle_pending` L305, `end_attempt` L320, `ledger_held` L356 (test-only)
  - `FrameDamage` (`src/gpu/retained/policy.rs:100`): `full` L102, `fraction` L123
  - `Decision` (`src/gpu/retained/policy.rs:152`): `direct` L154, `writes_scene` L171
  - `SceneMachine` (`src/gpu/retained/policy.rs:270`): `new` L272, `state` L294, `size` L304, `bytes` L310, `counters` L315, `streak` L321 (test-only), `device_lost` L327, `drop_if_unwanted` L349, `event` L388, `begin_frame` L414, `select` L439, `budget_key` L557, `end_attempt` L568, `finish` L610
  - `SampleChoice` (`src/gpu/samples.rs:41`): `samples` L44
  - `AttachmentRetry` (`src/gpu/samples.rs:143`): `begin_attempt` L145, `blocks` L150, `created` L164, `end_attempt` L169
  - `ScopeErrors` (`src/gpu/scope.rs:13`): `then` L15
  - `Skip` (`src/gpu/shadow.rs:124`): `counted` L127
  - `ShadowState` (`src/gpu/shadow.rs:336`): `new` L337, `ensure_pipeline` L347, `pipeline` L355, `record_budget_fallback` L360, `budget_fallbacks` L365
  - `Renderer` (`src/gpu/surface.rs:58`): `new` L62, `resize` L125, `attach_memory` L151, `fit_memory` L159, `set_budget` L165, `stats` L170, `begin_attempt` L175, `end_attempt` L181, `wants_path_frame` L187, `has_deferred_paths` L193, `on_device_lost` L199, `take_loss_report` L204, `surface_stalled` L209, `render` L221
  - `TargetPool` (`src/gpu/targets.rs:105`): `new` L108, `ensure_pipeline` L137, `msaa_desc` L152, `attach` L163, `detach` L180, `begin_frame` L186, `acquire` L196, `ensure_scene` L219, `drop_scene` L252, `scene_bytes` L261, `scene_view` L273, `copy_scene_to` L279, `release_idle` L390, `release_next_idle` L399, `idle_reclaimable` L407, `release_idle_msaa` L412, `unreserve_msaa` L422, `end_frame` L430, `fit_to_quota` L442, `idle_deadline` L448, `over_quota` L454, `format` L459, `set_transient_attachments` L466 (test-only), `slot_of` L472 (test-only), `output` L482, `bytes` L487, `bytes_transient` L492, `viewport_count` L497, `created` L502, `viewport_created` L507, `book` L512, `view` L524, `bind_group` L529
  - `TargetFormat` (`src/gpu/targets/book.rs:54`): `bytes_per_pixel` L56
  - `TargetUsage` (`src/gpu/targets/book.rs:70`): `union` L88, `contains` L93
  - `TargetDesc` (`src/gpu/targets/book.rs:107`): `viewport` L109, `scene` L119, `msaa` L134, `checked_bytes` L147, `bytes` L155
  - `TargetOwner` (`src/gpu/targets/book.rs:166`): `kind` L168
  - `FramePins` (`src/gpu/targets/book.rs:218`): `insert` L226, `contains` L235, `pin_scene` L240, `scene` L245
  - `Slot` (`src/gpu/targets/book.rs:314`): `serial` L325, `lifetime` L330
  - `PoolBook` (`src/gpu/targets/book.rs:484`): `new` L486, `detach` L506, `attach` L522, `begin_frame` L538, `acquire` L546, `ensure_persistent` L601, `drop_persistent` L632, `persistent` L644, `release_idle` L650, `release_idle_msaa` L656, `unreserve_msaa` L665, `idle_reclaimable` L682, `end_frame` L715, `fit_to_quota` L744, `idle_deadline` L772, `over_quota` L777, `quota` L785 (test-only), `held` L790, `bytes` L800, `bytes_of` L805, `bytes_transient` L813, `transient_bytes` L819, `has_idle` L836, `transient_count` L844, `created` L853, `viewport_created` L858, `slot` L863, `slot_count` L868, `msaa_slots` L874 (test-only), `slots_scanned` L880 (test-only)
  - `ShelfPacker` (`src/gpu/text_render.rs:40`): `new` L41, `allocate` L50, `reset` L74
  - `TextRenderer` (`src/gpu/text_render.rs:175`): `new` L176, `ensure_pipelines` L232, `color_atlas_bytes` L261, `color_bind_group` L269, `glyphs_dropped` L273, `glyphs_unsupported` L277, `texts_skipped` L281, `uploaded_bytes` L286, `set_counters` L290, `cache_entries` L296, `reset_if_overflowed` L301, `distrust` L324, `overflowed` L331, `fill_atlas` L338 (test-only), `queue_text` L350
  - `SubmitMarks` (`src/gpu/textures.rs:105`): `next` L107, `issue` L112, `cell` L118, `add_upload` L123, `waiting` L150, `drain` L155, `device_lost` L168, `upload_total` L176 (test-only)
  - `TextureStore` (`src/gpu/textures.rs:192`): `new` L194, `bytes` L209, `max_dimension` L214, `device_lost` L219, `lost_message` L224, `simulate_device_lost` L230 (test-only), `health` L236 (test-only), `create` L290, `note_submit` L350, `drain_progress` L363, `reclaim` L380, `update` L437, `destroy` L494, `info` L518, `settle` L528, `take_damage` L545, `report_mark` L551, `next_report` L557, `gpu_idle` L563, `upload_pending` L574 (test-only), `idle_count` L580 (test-only), `gpu_texture` L586 (test-only), `status` L592 (test-only), `revision` L601 (test-only), `len` L607 (test-only), `ledger` L613 (test-only), `metadata_len` L620 (test-only)
  - `GpuTimer` (`src/gpu/timer.rs:70`): `new` L73, `reserve` L96, `distrust` L112, `next_pass` L119, `writes` L127, `rewind` L136, `resolve` L142, `collect` L164, `take_total_ns` L201
  - `PostMultipliedOutput` (`src/gpu/unpremultiply.rs:66`): `new` L69, `held_bytes` L135, `resized` L149, `settle` L164, `staging` L182, `draw` L232, `resolve` L264
- `impl Trait for Type`:
  - `FrameRoom for LayerRoom` (`src/gpu/draw.rs:257`): `fits`, `admit`
  - `SceneStore for SceneRoom` (`src/gpu/draw.rs:472`): `pool`
  - `SceneBudget for SceneRoom` (`src/gpu/draw.rs:478`): `hard_fits`, `reserve`, `release`, `drop_texture`, `evict_idle`
  - `Drop for GpuLock` (`src/gpu/lock.rs:26`) (test-only): `drop`
  - `Drop for Watchdog` (`src/gpu/lock.rs:294`) (test-only): `drop`
  - `Default for PerSamples` (`src/gpu/pipeline.rs:25`): `default`
  - `SceneBudget for ScenePool` (`src/gpu/retained.rs:44`): `hard_fits`, `reserve`, `release`, `drop_texture`, `evict_idle`
  - `SceneStore for ScenePool` (`src/gpu/retained.rs:58`): `pool`
  - `super::admit::SceneHolder for SceneHold` (`src/gpu/retained.rs:377`): `scene_bytes`, `shed_scene`, `shed_idle`
  - `SceneBudget for LedgerOnly` (`src/gpu/retained.rs:405`): `hard_fits`, `reserve`, `release`, `drop_texture`, `evict_idle`
  - `Quota for CacheLink` (`src/gpu/targets/book.rs:262`): `quota`, `try_reserve`, `release`, `report`
  - `PoolState for PoolBook` (`src/gpu/targets/book.rs:1083`): `lent`, `persistent_desc`
- Phụ thuộc: `damage`, `display_list`, `error`, `geometry`, `graphics`, `memory`, `profile`, `resource`, `runtime`, `text`, `time`
- Được dùng bởi: `offscreen`, `platform`
- Test đơn vị trong module (`#[test]`): 420
- Test tích hợp (`tests/`): (không có tệp ghép theo tên hay import)

## graphics

- Hiển thị: `pub mod`
- Trách nhiệm: Graphics 2D (E5): logic vẽ riêng từng tính năng, tách khỏi `gpu/`.
- Tệp:
  - `src/graphics/blur_ref.rs` (test-only): Tham chiếu và mô hình CPU của `Blur`/`DropShadow` trên lớp (WP-BLUR `bl1`, `changes/WP-BLUR.md` 6.2; chỉ test, không thuộc API, không gọi mã nào của `gpu/`). Viết từ **văn bản** kế hoạch (3.3–3.7, phụ lục A), không đọc mã sản phẩm của blur (`gpu/blur_plan.rs` chưa có ở bước này).
  - `src/graphics/blur_ref/tests.rs` (test-only): (test đơn vị)
  - `src/graphics/clip_ref.rs` (test-only): Tham chiếu CPU của clip bo góc (WP-CLIP c0, `changes/WP-CLIP.md` 3.2, 3.3; chỉ test, không thuộc API, không gọi mã vẽ của engine).
  - `src/graphics/clip_ref/tests.rs` (test-only): (test đơn vị)
  - `src/graphics/effect.rs`: Tham số hiệu ứng vẽ (ADR 0019 mục 4): hiện có bóng giải tích của hình chữ nhật ([`BoxShadow`]), gắn vào hình bằng `RectPrimitive::with_shadow` (bóng ngoài, CSS `box-shadow`) và `RectPrimitive::with_inner_shadow` (bóng trong, CSS `inset`).
  - `src/graphics/golden_cpu.rs` (test-only): Ảnh tham chiếu sinh bằng CPU cho gradient và path (chỉ test). Tất định, không cần GPU, chạy ở mọi job CI. Ảnh nằm trong `tests/golden/cpu/` và là đích so sánh (dung sai 3/255 mỗi kênh, như golden hiện có) cho bộ vẽ GPU. Ảnh gradient đã là đích của bộ vẽ GPU (`tests/offscreen/paint.rs` dựng lại tám ô bằng `RectPrimitive::with_paint`); ảnh path chờ phần GPU của E5.4. Test này khoá bộ nội suy gradient và bộ tessellation path khỏi thay đổi ngoài ý muốn (dung sai CPU với CPU là 1/255 cho khác biệt `powf` giữa nền tảng).
  - `src/graphics/gradient.rs`: Gradient (E5.6): kiểu, kiểm tra dữ liệu và bộ nội suy chuẩn trên CPU. Vẽ qua display list bằng `RectPrimitive::with_paint` (bộ vẽ GPU, xem tài liệu của `RectPrimitive`).
  - `src/graphics/image.rs`: Ảnh làm nguồn vẽ (E5.3), phần thuần CPU: giải mã PNG có giới hạn và tay cầm có generation.
  - `src/graphics/layer_ref.rs` (test-only): Tham chiếu CPU của lớp (`Primitive::Layer`): ghép nhóm có opacity, lồng, lùi, mặt nạ SDF của hình (WP-LAYER b1, `changes/WP-LAYER.md` 3.7, 3.10, 6.1, 6.2; chỉ test, không thuộc API, không gọi mã vẽ của engine).
  - `src/graphics/layer_ref/tests.rs` (test-only): (test đơn vị)
  - `src/graphics/mod.rs`: (gốc module, mô tả ở trên)
  - `src/graphics/msaa.rs`: Khử răng cưa nhiều mẫu (MSAA) của bộ vẽ: lựa chọn công khai [`Msaa`]. Chỉ là dữ liệu; cấp attachment và vẽ ở `gpu/`.
  - `src/graphics/path.rs`: Path 2D, phần thuần CPU: dựng path có kiểm tra và tessellation bằng `lyon_tessellation`. Bộ vẽ (`gpu/path.rs`) giữ lưới qua khung và vẽ path của `Primitive::Path` (WP-PATH b3).
  - `src/graphics/path_ref.rs` (test-only): Tham chiếu CPU của path, rasterize như phần cứng (WP-PATH b1, `changes/WP-PATH.md` 3.14, 6.1, 6.4; chỉ test).
  - `src/graphics/shadow_ref.rs` (test-only): Tham chiếu CPU cho bóng đổ của hình chữ nhật bo góc (chỉ test, không thuộc API công khai, không đổi hành vi sản phẩm). Tất định, tính bằng `f64`, không cần GPU, không thêm phụ thuộc. Là đích so sánh cho bóng giải tích của bộ vẽ GPU (bóng ngoài/bóng trong của hình chữ nhật bo góc) và cho các test biên của chuỗi hiệu ứng.
  - `src/graphics/shadow_ref/tests.rs` (test-only): (test đơn vị)
  - `src/graphics/texture.rs`: Texture của ứng dụng (ADR 0013): các kiểu công khai ([`TextureHandle`], [`TextureStatus`], [`TextureFailure`], [`TextureInfo`]; dùng qua `OffscreenRenderer::create_texture` và các hàm cùng nhóm), và phần thuần CPU của kho: kiểm kích thước, nhân alpha CPU, vòng đời tạo/cập nhật/huỷ với trạng thái và `content_revision` của ADR 0013 QĐ-5 trên `ResourceTable` và `ResourceLedger` (ADR 0015 QĐ-2, QĐ-4, QĐ-13).
  - `src/graphics/texture/ownership_model.rs` (test-only): Mô hình sở hữu ngẫu nhiên (Codex wp-t1-r4, kiểm chứng độc lập): viết từ các bất biến của ADR 0015 (QĐ-4, QĐ-5) và ADR 0013 (QĐ-5), **không** từ cấu trúc của `ResourceLedger` hay `Textures`.
  - `src/graphics/texture/tests.rs` (test-only): (test đơn vị)
- API (mục `pub` cấp tệp gốc `src/graphics/mod.rs`):
  - mod: `effect` [L3](../crates/macon-engine/src/graphics/mod.rs#L3), `gradient` [L4](../crates/macon-engine/src/graphics/mod.rs#L4), `image` [L5](../crates/macon-engine/src/graphics/mod.rs#L5), `msaa` [L6](../crates/macon-engine/src/graphics/mod.rs#L6), `path` [L7](../crates/macon-engine/src/graphics/mod.rs#L7), `texture` [L11](../crates/macon-engine/src/graphics/mod.rs#L11)
- Phương thức (`impl Type`):
  - `BoxShadow` (`src/graphics/effect.rs:98`): `new` L100, `css` L111, `with_spread` L123
  - `GradientStop` (`src/graphics/gradient.rs:45`): `new` L47
  - `LinearGradient` (`src/graphics/gradient.rs:193`): `new` L196, `start` L222, `end` L227, `stops` L232, `spread` L237, `interpolation` L242, `sample` L261
  - `RadialGradient` (`src/graphics/gradient.rs:281`): `new` L284, `center` L310, `radius` L315, `stops` L320, `spread` L325, `interpolation` L330, `sample` L349
  - `DecodeLimits` (`src/graphics/image.rs:73`): `new` L76, `with_max_workspace_bytes` L86, `total_budget_bytes` L93
  - `DecodedImage` (`src/graphics/image.rs:116`): `from_rgba8` L119, `width` L135, `height` L140, `rgba` L145
  - `PathBuilder` (`src/graphics/path.rs:148`): `new` L150, `move_to` L196, `line_to` L222, `quad_to` L230, `cubic_to` L241, `close` L252, `finish` L262
  - `Path` (`src/graphics/path.rs:403`): `segment_count` L405
  - `StrokeStyle` (`src/graphics/path.rs:902`): `new` L906, `with_join` L922, `with_cap` L929, `with_miter_limit` L935
- `impl Trait for Type`:
  - `From<Color> for Paint` (`src/graphics/gradient.rs:369`): `from`
  - `From<LinearGradient> for Paint` (`src/graphics/gradient.rs:375`): `from`
  - `From<RadialGradient> for Paint` (`src/graphics/gradient.rs:381`): `from`
  - `Default for DecodeLimits` (`src/graphics/image.rs:99`): `default`
  - `PartialEq for Path` (`src/graphics/path.rs:368`): `eq`
  - `Default for Bounds` (`src/graphics/path.rs:646`): `default`
  - `GeometryBuilder for Collector` (`src/graphics/path.rs:997`): `add_triangle`
  - `FillGeometryBuilder for Collector` (`src/graphics/path.rs:1010`): `add_fill_vertex`
  - `StrokeGeometryBuilder for Collector` (`src/graphics/path.rs:1019`): `add_stroke_vertex`
  - `From<Error> for Stop` (`src/graphics/path.rs:1472`): `from`
  - `Default for ByTexture` (`src/graphics/texture.rs:208`): `default`
  - `Drop for AbandonOnUnwind` (`src/graphics/texture.rs:707`): `drop`
- Phụ thuộc: `error`, `geometry`, `resource`
- Được dùng bởi: `display_list`, `gpu`, `headless`, `offscreen`, `runtime`
- Test đơn vị trong module (`#[test]`): 258
- Test tích hợp (`tests/`):
  - `api_hygiene.rs` (theo import; 18 test)
  - `clip.rs` (theo import; 11 test)
  - `image_decode.rs` (theo import; 20 test)

## headless

- Hiển thị: `pub mod`
- Trách nhiệm: Chạy một `App` không cửa sổ: cùng trait `App`, cùng `Context`, cùng `LoopState`/hẹn giờ/`Proxy` với đường cửa sổ. Dùng cho test animation, screenshot và CI không có màn hình.
- Tệp: `src/headless.rs`
- API (mục `pub` cấp tệp gốc `src/headless.rs`):
  - struct: `HeadlessConfig` [L60](../crates/macon-engine/src/headless.rs#L60), `HeadlessRunner` [L915](../crates/macon-engine/src/headless.rs#L915), `InputScript` [L366](../crates/macon-engine/src/headless.rs#L366)
  - enum: `TimeMode` [L38](../crates/macon-engine/src/headless.rs#L38)
  - fn: `run` [L967](../crates/macon-engine/src/headless.rs#L967)
  - const: `DEFAULT_MAX_EVENTS` [L81](../crates/macon-engine/src/headless.rs#L81), `MAX_SCRIPT_EVENTS` [L88](../crates/macon-engine/src/headless.rs#L88)
- Phương thức (`impl Type`):
  - `HeadlessConfig` (`src/headless.rs:90`): `new` L116, `with_scale_factor` L130, `with_time` L137, `with_duration` L144, `with_prefer_software` L151, `with_max_events` L158, `with_msaa` L166
  - `InputScript` (`src/headless.rs:452`): `new` L454, `push` L490, `with` L548, `type_text` L573, `with_key` L649, `with_ime_commit` L697, `len` L819, `is_empty` L824
  - `HeadlessRunner` (`src/headless.rs:920`): `new` L922, `with_script` L930, `run` L944
- `impl Trait for Type`:
  - `Waker for HeadlessWaker` (`src/headless.rs:181`): `wake`
  - `Pacer for RealPacer` (`src/headless.rs:202`): `now`, `wait`
  - `Pacer for VirtualPacer` (`src/headless.rs:237`): `now`, `wait`
- Phụ thuộc: `error`, `geometry`, `graphics`, `memory`, `offscreen`, `profile`, `resource`, `runtime`, `text`, `time`
- Được dùng bởi: (không module nào trong crate)
- Test đơn vị trong module (`#[test]`): 75
- Test tích hợp (`tests/`):
  - `headless.rs` (theo tên; 8 test)
  - `headless_clipboard.rs` (theo tên; 7 test)
  - `headless_script.rs` (theo tên; 9 test)
  - `alpha_pixels.rs` (theo import; 11 test)
  - `api_hygiene.rs` (theo import; 18 test)

## memory

- Hiển thị: `pub mod`
- Trách nhiệm: Sổ cái bộ nhớ cache dùng chung (ADR 0017 QĐ-12, QĐ-12.1–12.4): đăng ký cache, đặt trước byte trước khi cấp phát, chia hạn mức theo loại, hồ sơ bộ nhớ và mức áp lực. Dữ liệu thuần, không gọi `wgpu`/`winit`.
- Tệp:
  - `src/memory/mod.rs`: (gốc module, mô tả ở trên)
  - `src/memory/tests.rs` (test-only): (test đơn vị)
- API (mục `pub` cấp tệp gốc `src/memory/mod.rs`):
  - struct: `CacheDesc` [L198](../crates/macon-engine/src/memory/mod.rs#L198), `CacheHandle` [L264](../crates/macon-engine/src/memory/mod.rs#L264), `CacheStats` [L339](../crates/macon-engine/src/memory/mod.rs#L339), `KindStats` [L365](../crates/macon-engine/src/memory/mod.rs#L365), `MemoryLedger` [L780](../crates/macon-engine/src/memory/mod.rs#L780), `MemoryStats` [L382](../crates/macon-engine/src/memory/mod.rs#L382)
  - enum: `CacheError` [L279](../crates/macon-engine/src/memory/mod.rs#L279), `CacheKind` [L61](../crates/macon-engine/src/memory/mod.rs#L61), `MemoryPressure` [L102](../crates/macon-engine/src/memory/mod.rs#L102), `MemoryProfile` [L48](../crates/macon-engine/src/memory/mod.rs#L48), `Reservation` [L318](../crates/macon-engine/src/memory/mod.rs#L318)
  - fn: `limit_for` [L158](../crates/macon-engine/src/memory/mod.rs#L158)
  - const: `TEXT_LAYOUT_INTERIM_LIMIT` [L39](../crates/macon-engine/src/memory/mod.rs#L39)
- Phương thức (`impl Type`):
  - `CacheDesc` (`src/memory/mod.rs:211`): `new` L213, `with_instance` L225, `with_weight` L232, `with_min_bytes` L239
  - `Reservation` (`src/memory/mod.rs:329`): `is_granted` L331
  - `MemoryStats` (`src/memory/mod.rs:401`): `cache` L403, `kind` L410
  - `MemoryLedger` (`src/memory/mod.rs:804`): `new` L806, `with_profile` L811, `register_cache` L855, `unregister_cache` L880, `set_cache_weight` L892, `try_reserve` L902, `release` L907, `report_cache` L913, `cache_quota` L918, `memory_profile` L923, `set_memory_profile` L930, `memory_pressure` L939, `set_memory_pressure` L945, `kind_limit` L954, `sweep_orphans` L960, `memory_stats` L965
- `impl Trait for Type`:
  - `fmt::Display for CacheError` (`src/memory/mod.rs:294`): `fmt`
  - `std::error::Error for CacheError` (`src/memory/mod.rs:313`): (không có `fn`)
  - `fmt::Debug for MemoryLedger` (`src/memory/mod.rs:784`): `fmt`
  - `Default for MemoryLedger` (`src/memory/mod.rs:798`): `default`
  - `Drop for CacheLink` (`src/memory/mod.rs:1048`): `drop`
- Phụ thuộc: (không module nào trong crate)
- Được dùng bởi: `gpu`, `headless`, `offscreen`, `platform`, `resource`, `runtime`, `text`
- Test đơn vị trong module (`#[test]`): 22
- Test tích hợp (`tests/`): (không có tệp ghép theo tên hay import)

## offscreen

- Hiển thị: `pub mod`
- Trách nhiệm: Vẽ display list ra ảnh RGBA không cần cửa sổ (screenshot, ảnh golden).
- Tệp:
  - `src/offscreen.rs`: (gốc module, mô tả ở trên)
  - `src/offscreen/fault_tests.rs` (test-only): Lượt vẽ gặp lỗi GPU ở từng chặng (issue #202, bảng ở `changes/FIX-202.md`): `render` phải trả đúng loại `Err`, không panic, không trả ảnh; byte GPU đang giữ về giá trị trước lượt; lượt kế tiếp vẽ đúng (hoặc báo mất device, nếu lỗi là mất device). Lỗi tiêm bằng `gpu::frame_fault`, không cần GPU hết bộ nhớ thật. Mỗi chặng chạy ở hai trạng thái ([`Start`]): bộ vẽ mới, và bộ vẽ đã vẽ đúng một khung nên đang giữ viewport, atlas, `R`, attachment, timer.
  - `src/offscreen/idle_tests.rs` (test-only): Chính sách mục rảnh của pool target trên GPU (WP-RT1 b5, 3.2, 7.2): `N_IDLE = 2`, `T_IDLE = 1 s`, tuổi đo bằng nguồn thời gian của host (`render_attempt` nhận `now`), ở đây là đồng hồ giả. Bảng 2.3 (c) trên GPU phải bằng dòng "Mô hình" của kế hoạch (cũng là số của mô hình CPU, `gpu::targets::tests`); T-idle-first: ô rảnh quá `T_IDLE` bị thả ở khung kế dù `idle ≤ N_IDLE`. Sau mỗi khung phần pool giữ ≤ hạn mức (P-1). Mỗi ca in một dòng `MEASURED rt1 b5` cho `changes/WP-RT1.md` mục 11.
  - `src/offscreen/msaa_budget_tests.rs` (test-only): Ngân sách của vẽ 4 mẫu offscreen (WP-MSAA b4, `changes/WP-MSAA.md` 3.5, mục 4): khung xin chỗ cho attachment qua bốn nhánh N1–N4, hạ cả khung xuống 1 mẫu khi thiếu chỗ (đếm một lần mỗi lần thử), attachment rảnh không bao giờ làm bỏ primitive, và tổng byte giữ không vượt trần ở thời điểm nào. Bật 4 mẫu bằng `OffscreenConfig::with_msaa`; ca đổi số mẫu giữa hai khung gọi thẳng `Gpu::set_samples`.
  - `src/offscreen/msaa_random_tests.rs` (test-only): Bộ ngẫu nhiên GPU của WP-MSAA b8 (`changes/WP-MSAA.md` 6.3, 6.5): 2.000 ca, hạt giống cố định [`SEED`], mỗi ca vẽ cùng một display list ở `Off` và `X4`. Cảnh: hình (bo góc, viền, alpha), gradient tuyến tính và xuyên tâm, bóng ngoài và trong, chữ, 0–4 viewport (cỡ trùng nhau, trùng cỡ đích, và khác nhau; có chữ và clip bên trong), clip lồng tới ba mức (cả quanh viewport), bốn scale, nền đục và trong suốt, cờ `R`. Ngân sách theo sáu loại: đủ, thiếu vừa, thiếu nhiều, `R` vừa khít và `R` thiếu một byte (hai điều kiện của 6.5, trên cảnh có viewport và ô rảnh của khung trước), và ngẫu nhiên quanh các ngưỡng. Làn `R` lặp lại nguyên khung trước ở nửa số khung: cảnh mới mỗi khung là damage lớn liên tiếp, engine vẽ thẳng và bỏ `R` (`N_LARGE_STREAK`), nên không có ca 6.5 nào nếu không lặp. Cỡ chữ lấy từ một tập nhỏ để atlas glyph không đầy (khung vẽ lại thì `instance_bytes` cộng cả lần vẽ bỏ dở).
  - `src/offscreen/msaa_scene_tests.rs` (test-only): Vẽ 4 mẫu offscreen khi khung có viewport hoặc có `R` (WP-MSAA b5, `changes/WP-MSAA.md` 3.5–3.7, 6.5): attachment theo cỡ dùng chung, đường F resolve vào `R`, `R` và ngân sách, hạn mức lớp (bảng 3.7), đổi số mẫu giữa hai khung, và chuỗi khung ngẫu nhiên. Bật 4 mẫu như `msaa_budget_tests`.
  - `src/offscreen/msaa_tests.rs` (test-only): Vẽ 4 mẫu offscreen (WP-MSAA b3, `changes/WP-MSAA.md` 3.3, 3.4, mục 5): đường D vẽ lớp chính vào MỘT attachment 4 mẫu của pool rồi resolve vào đích 1 mẫu trong cùng pass; số pass, submit; đường lùi của kế hoạch; ảnh so với `Off`; clip. Khung có viewport hoặc `R` (b5) có thêm `msaa_scene_tests`. Bật bằng cấu hình công khai (`OffscreenConfig::with_msaa`, b6).
  - `src/offscreen/paint_tests.rs` (test-only): Phương án lùi của gradient trên adapter thật, phần cần đọc trạng thái trong crate (WP-GRAD 4.2 X4): lý do lùi theo bộ đếm nội bộ (`PaintFallback`), device không có storage buffer (móc test xin device với giới hạn 0: device thật, giới hạn thật), và damage: lùi vì ngân sách hay vì trần stop làm khung "thiếu" (toàn khung); lùi vì device thì không (tất định theo từng hình và device). Thêm damage khi chỉ đổi giá trị stop (Codex grad-r2): có damage phủ mọi pixel đổi, cùng nội dung ở `Arc` khác con trỏ thì không.
  - `src/offscreen/path_msaa_tests.rs` (test-only): Path ở 4 mẫu (WP-PATH b5, `changes/WP-PATH.md` 3.9, 3.10, 3.14, 6.1) trên adapter thật: sáu ô golden ở `Msaa::X4` và `Msaa::Auto` so với tham chiếu CPU 4 mẫu cùng lưới (G-1) và thống kê so ảnh 16 điểm (G-3), bốn ca cạnh của 3.14 và một trạng thái snap ở `X4`, clip 4 mẫu theo quy tắc scissor của WP-MSAA 3.9, `Auto` chỉ cấp attachment (và pipeline 4 mẫu) cho pass có path, hạ về 1 mẫu khi thiếu chỗ (ảnh giống `Off`, đếm một lần), và đổi 4 → 1 mẫu vẽ lại mọi path. Khung không path ở `Auto` có đủ bộ đếm I-P1 như `Off` trên đồng hồ ảo, và cờ lớp không được đặt ở `Off` hay chép khi khung không có attachment.
  - `src/offscreen/path_paint_tests.rs` (test-only): Gradient trên path ở `Msaa::Off` (WP-PATH b4, `changes/WP-PATH.md` 3.1, 3.8, 3.11, 3.15, 6.1 G-4): ảnh so với tham chiếu CPU (`graphics::path_ref`) của **cùng lưới**, màu nguồn `sample(tâm pixel)` trong hệ của path; gradient dịch cùng `offset`; thứ tự quyết định của 3.8 (chỗ cho bản ghi 32 B trước gradient; lùi về `color` vì trần stop, ngân sách hay device không hỗ trợ) và bộ đếm `effects_skipped`, `paths_dropped`.
  - `src/offscreen/path_tests.rs` (test-only): Path trên adapter thật ở `Msaa::Off` (WP-PATH b3, `changes/WP-PATH.md` 3.5–3.15, 6.1): ảnh so với tham chiếu CPU (`graphics::path_ref`) của **cùng lưới** mà cache dựng, bốn ca cạnh của 3.14, một trạng thái snap cho cạnh nằm giữa hai nút, khoảng trộn khi nhiều lớp mờ, gộp lượt vẽ, ngân sách và bộ đếm của 3.15, `offset`, damage và `R`, headless (hoãn path, van redraw tự xin) và offscreen không áp công tối đa mỗi khung.
  - `src/offscreen/path_tests/random.rs` (test-only): Ngẫu nhiên GPU của path (WP-PATH b7, `changes/WP-PATH.md` 6.4, 6.1, 3.14, 3.15): bộ sinh tất định, Oracle 1 và bộ đếm trong khung trên GPU, Oracle 2 và Oracle 4 trên CPU. Đặt trong thư viện vì Oracle 1 cần lưới của cache (`Path::fill_mesh`/`stroke_mesh`, `pub(crate)`) và tham chiếu `cfg(test)` (`graphics::path_ref`): test tích hợp ở `tests/offscreen/` không thấy chúng. Phần chỉ cần API công khai (Oracle 3 ngoài miền) nằm ở `tests/offscreen/path_random.rs`.
  - `src/offscreen/path_tests/random/generator.rs` (test-only): Bộ sinh của Oracle 1–4 (WP-PATH b7, 6.4): PRNG tất định, đoạn path, loại hình, lớp, ca và chọn một ca bằng `MACON_PATH_RANDOM_CASE`. Mỗi ca có hạt riêng theo (scale, chỉ số) nên tái hiện được một mình.
  - `src/offscreen/path_tests/random/leaving.rs` (test-only): Cạnh ra ngoài đích (b7 fix1, `changes/WP-PATH.md` 3.14 và mục 10): phép dò cắt theo khối cắt trên chính device mà Oracle 1 dùng để chọn mô hình tham chiếu ([`clipping_on`]), ca tối giản một render (H2: GPU cắt tam giác, sinh đỉnh mới) và H3 (đỉnh gửi lên GPU khác đỉnh tham chiếu, CPU). Phép quét khoảng cách của H1 chỉ còn trong mục 10 (số đo và cách tái hiện), không còn mã.
  - `src/offscreen/path_tests/random/reference.rs` (test-only): Dựng tham chiếu và so của Oracle 1 (WP-PATH b7, 6.1, 3.14): list của một lần vẽ, scissor và vùng lọt của clip, lớp đặt trên đích theo mô hình cắt của adapter, tham chiếu `path_ref::Frame` theo thứ tự list, và phép so G-1/G-2/G-4.
  - `src/offscreen/path_tests/random/winding_oracle.rs` (test-only): Oracle 2 và Oracle 4 của bộ ngẫu nhiên (WP-PATH b7, 6.4; CPU, cùng bộ sinh, `offset = 0`): số vòng quấn và khoảng cách tới đường tâm làm phẳng ở `τ_o` theo đúng khoảng an toàn của 6.4; lưới tô bội ≤ 1; lưới nét: in phần trăm mẫu bội > 1. Tách khỏi `random.rs` ở b7 fix4 (chỉ dời mã, không đổi logic); hàm hình học dùng chung (làm phẳng, khoảng cách, số vòng quấn) là `pub(super)` cho Oracle 1 và nhãn hình của bộ sinh.
  - `src/offscreen/plan_tests.rs` (test-only): Khung vẽ qua kế hoạch (WP-RT1 b2): kế toán instance khi hoãn encode (3.5), đường lùi của bản phát hành khi `FramePlan::validate` từ chối (3.3 "Sai trong bản phát hành"), và nguồn thời gian của host nối vào pool (3.2 "Đồng hồ", P-11).
  - `src/offscreen/retained_tests.rs` (test-only): Render target bền vững `R` trên adapter thật (lavapipe/WARP; `MACON_REQUIRE_GPU=1` ở CI): oracle ảnh (bộ vẽ có `R` và bộ vẽ cờ tắt cho cùng ảnh từng byte), cờ tắt không đổi gì, byte `R` trong sổ cái, các sự kiện thật của bảng QĐ-9.1 (đổi cỡ, mất device, hạn mức tụt, trần cứng, lỗi scope, lỗi cấp `R`, atlas đầy), thứ tự trần cứng/sổ, trạng thái ổn định; phép nhận chỗ (`gpu/admit.rs`): `R` bị thả TRƯỚC khi tạo atlas màu / texture viewport / texture của ứng dụng hay bỏ primitive, kiểm bằng nhật ký thứ tự và đỉnh tổng GPU, cùng đột biến. Bảng: `changes/E-D3.md` mục 5.2.
  - `src/offscreen/scene_pool_tests.rs` (test-only): `R` là ô bền của pool target (WP-RT1 b4, 3.9): byte `R` nằm trong pool và được đếm đúng một lần (B-1), `R` bị pin suốt khung dùng nó (C-18), yêu cầu thả hay đổi cỡ `R` lúc đang bị pin được hoãn tới khi pin nhả (3.8, P-12, `scene_release_pending`). Mỗi ca in một dòng `MEASURED rt1 b4` cho `changes/WP-RT1.md` mục 11.
  - `src/offscreen/shadow_random_tests.rs` (test-only): Ngẫu nhiên GPU của bóng (WP-SHADOW kế hoạch 4.4, SHADOW-b): 2.000 ca (500 ca × 4 scale), mỗi ca một ô 24 × 24 dp trên canvas 600 × 480 dp, bọc trong một `ClipGroup` đúng bằng ô (phần bóng ra ngoài ô bị cắt nên các ô không ảnh hưởng nhau). Mỗi scale vẽ HAI lần: nền đục `BG` và nền trong suốt (alpha 0).
  - `src/offscreen/shadow_tests.rs` (test-only): Golden GPU của bóng (WP-SHADOW, kế hoạch 4.2, 4.3): ảnh bộ vẽ offscreen (lavapipe ở home1/CI) so tham chiếu CPU `graphics::shadow_ref` (rect sắc: lời giải đóng erf; rect bo góc: phép chập số) tính tại chỗ trên nền đục, 4 scale; X11 (σ = 0 và ba ca bỏ), X4 (lùi vì ngân sách), bộ đếm bộ nhớ, ngưỡng `SIGMA_IDENTITY_PX`, damage và `R`. Thêm theo Codex shadow-r1: spread hữu hạn rất lớn (kẹp), gradient chắc chắn lùi không giữ byte paint của bóng, thang lùi bóng → paint → hình ở ngân sách sát mép (P-7), `R` bị thả khi nhận chỗ cho bóng, damage qua segment, hai hình có bóng chồng nhau. Thêm theo Codex shadow-r2: bóng trên đích trong suốt (so RGB alpha thẳng ở `a >= 0,25` và alpha). Dòng `MEASURED` in lệch tối đa thật (đơn vị 1/255, sRGB 8 bit).
  - `src/offscreen/stats_tests.rs` (test-only): Ba trường `FrameStats` của WP-RT1 (3.10, QĐ-12, QĐ-14): `targets_created`, `transient_peak_bytes`, `pinned_over_quota_bytes`; và D-1: nợ hạn mức của ô bị pin được trả cuối lần thử, trước khung sau. Mỗi ca in một dòng `MEASURED rt1 b6` cho `changes/WP-RT1.md` mục 11.
  - `src/offscreen/submit_tests.rs` (test-only): Số lần gửi lệnh lên queue của một lần thử offscreen (WP-RT1 b1–b3, bảng 3.6, bất biến S-1): bộ đếm nội bộ `FrameWork::submits`, đếm ở `Gpu::submit_frame`. Từ b3 mọi việc của một lần thử (mọi pass, chép `R`, resolve timestamp của profiler và của timer cũ, chép ảnh về) nằm trong một encoder, một submit; lần vẽ bị bỏ vì atlas đầy không submit. Mỗi trường hợp in một dòng `MEASURED rt1 submits` để số đo vào được `changes/WP-RT1.md` mục 11.
  - `src/offscreen/texture_tests.rs` (test-only): Texture của ứng dụng trên adapter thật (lavapipe/WARP; `MACON_REQUIRE_GPU=1` ở CI): V4, V5, V6 của ADR 0013, ngân sách, kết quả GPU thật gắn với từng thao tác (lỗi validation thật tiêm trong scope của thao tác), hợp đồng của `make` thật, 1.000 vòng tạo/huỷ, 100.000 vòng tạo/huỷ không vẽ. Bảng: `changes/WP-T2.md` mục 1.
- API (mục `pub` cấp tệp gốc `src/offscreen.rs`):
  - struct: `Image` [L225](../crates/macon-engine/src/offscreen.rs#L225), `OffscreenConfig` [L117](../crates/macon-engine/src/offscreen.rs#L117), `OffscreenRenderer` [L275](../crates/macon-engine/src/offscreen.rs#L275)
- Phương thức (`impl Type`):
  - `OffscreenConfig` (`src/offscreen.rs:130`): `new` L142, `with_prefer_software` L153, `with_profile_level` L171, `with_retained_target` L198, `with_msaa` L215
  - `Image` (`src/offscreen.rs:234`): `pixel` L236, `max_channel_diff` L251, `write_png` L263
  - `OffscreenRenderer` (`src/offscreen.rs:286`): `new` L290, `set_profile_level` L368, `last_frame_stats` L375, `resource_stats` L380, `set_gpu_timing` L387, `take_gpu_time_ns` L398, `adapter_name` L403, `render` L426, `set_budget` L659, `create_texture` L697, `update_texture` L713, `destroy_texture` L726, `texture_info` L733, `max_texture_dimension` L738
- `impl Trait for Type`:
  - `std::ops::Deref for Serialized` (`src/offscreen.rs:85`): `deref`
  - `std::ops::DerefMut for Serialized` (`src/offscreen.rs:92`): `deref_mut`
  - `Drop for Serialized` (`src/offscreen.rs:98`): `drop`
- Phụ thuộc: `display_list`, `error`, `geometry`, `gpu`, `graphics`, `memory`, `profile`, `resource`, `text`, `time`
- Được dùng bởi: `headless`
- Test đơn vị trong module (`#[test]`): 251
- Test tích hợp (`tests/`):
  - `offscreen.rs` (theo tên; 30 test)
  - `alpha_pixels.rs` (theo import; 11 test)
  - `api_hygiene.rs` (theo import; 18 test)
  - `budget.rs` (theo import; 10 test)
  - `clip.rs` (theo import; 11 test)
  - `hardening_repro.rs` (theo import; 16 test)
  - `hardening_repro2.rs` (theo import; 10 test)
  - `headless.rs` (theo import; 8 test)
  - `lifecycle.rs` (theo import; 5 test)
  - `limits.rs` (theo import; 6 test)
  - `qa_p5_budget.rs` (theo import; 4 test)
  - `text_color.rs` (theo import; 18 test)
  - `text_spans_render.rs` (theo import; 1 test)
  - `viewport_text.rs` (theo import; 4 test)

## platform

- Hiển thị: `pub mod`
- Trách nhiệm: Cửa sổ và vòng lặp sự kiện. Event-driven: chỉ vẽ khi có `RedrawRequested`.
- Tệp:
  - `src/platform/alarm.rs`: Chuông báo hẹn giờ cho lúc vòng lặp của winit không quay.
  - `src/platform/clipboard.rs`: Clipboard văn bản của hệ điều hành qua `arboard` (ADR 0016 QĐ-9, phương án A). Chỉ đường cửa sổ dùng; quy tắc (cử chỉ, focus, giới hạn byte, chuẩn hoá kết quả) nằm ở `runtime::clipboard`, ở đây chỉ gọi OS và đổi lỗi.
  - `src/platform/input.rs`: Ánh xạ input của winit sang kiểu của Macon (chỗ DUY NHẤT đổi kiểu winit thành input của engine).
  - `src/platform/mod.rs`: (gốc module, mô tả ở trên)
  - `src/platform/window_frame.rs`: Khung cửa sổ tự vẽ: thuộc tính theo hệ điều hành, áp `WindowCommand`, trạng thái phóng to và dải đổi cỡ ở mép. Phần quyết định không chạm cửa sổ thật mà qua `FrameWindow`, nên test được bằng cửa sổ giả.
  - `src/platform/window_frame_tests.rs` (test-only): Test của `window_frame` bằng cửa sổ giả ghi lại lời gọi.
- API (mục `pub` cấp tệp gốc `src/platform/mod.rs`):
  - fn: `run` [L216](../crates/macon-engine/src/platform/mod.rs#L216)
  - `pub use`: `App` [L26](../crates/macon-engine/src/platform/mod.rs#L26), `Context` [L24](../crates/macon-engine/src/platform/mod.rs#L24), `PlatformEvent` [L26](../crates/macon-engine/src/platform/mod.rs#L26), `RedrawMode` [L26](../crates/macon-engine/src/platform/mod.rs#L26), `WindowCommand` [L32](../crates/macon-engine/src/platform/mod.rs#L32), `WindowConfig` [L26](../crates/macon-engine/src/platform/mod.rs#L26), `WindowFrame` [L32](../crates/macon-engine/src/platform/mod.rs#L32)
- `impl Trait for Type`:
  - `Drop for Alarm` (`src/platform/alarm.rs:119`): `drop`
  - `ClipboardBackend for UnavailableClipboard` (`src/platform/clipboard.rs:25`): `get_text`, `set_text`
  - `ClipboardBackend for ArboardBackend` (`src/platform/clipboard.rs:56`): `get_text`, `set_text`
  - `Waker for WinitWaker` (`src/platform/mod.rs:266`): `wake`
  - `ApplicationHandler for Runner` (`src/platform/mod.rs:597`): `resumed`, `user_event`, `new_events`, `about_to_wait`, `window_event`
  - `FrameWindow for Window` (`src/platform/window_frame.rs:34`): `drag`, `drag_resize`, `minimize`, `set_maximized`, `is_maximized`, `is_minimized`, `inner_size`, `show_menu`
- Phụ thuộc: `error`, `geometry`, `gpu`, `memory`, `profile`, `resource`, `runtime`, `text`, `time`
- Được dùng bởi: (không module nào trong crate)
- Test đơn vị trong module (`#[test]`): 130
- Test tích hợp (`tests/`):
  - `alpha_pixels.rs` (theo import; 11 test)
  - `api_hygiene.rs` (theo import; 18 test)
  - `headless.rs` (theo import; 8 test)
  - `headless_clipboard.rs` (theo import; 7 test)
  - `headless_script.rs` (theo import; 9 test)

## profile

- Hiển thị: `pub mod`
- Trách nhiệm: Profiler khung (ADR 0017 QĐ-14, QĐ-14.1, QĐ-15): số đo của MỘT lần thử khung ([`FrameStats`]), mức đo ([`ProfileLevel`]) và bảng p50/p95/p99 dựng từ một chuỗi `FrameStats` ([`FrameReport`]).
- Tệp: `src/profile.rs`
- API (mục `pub` cấp tệp gốc `src/profile.rs`):
  - struct: `FrameReport` [L697](../crates/macon-engine/src/profile.rs#L697), `FrameStats` [L235](../crates/macon-engine/src/profile.rs#L235), `GpuSample` [L216](../crates/macon-engine/src/profile.rs#L216), `Percentiles` [L632](../crates/macon-engine/src/profile.rs#L632)
  - enum: `DirectReason` [L175](../crates/macon-engine/src/profile.rs#L175), `FrameAttemptOutcome` [L72](../crates/macon-engine/src/profile.rs#L72), `ProfileLevel` [L34](../crates/macon-engine/src/profile.rs#L34), `RenderPath` [L160](../crates/macon-engine/src/profile.rs#L160), `SceneTargetState` [L200](../crates/macon-engine/src/profile.rs#L200)
- Phương thức (`impl Type`):
  - `FrameAttemptOutcome` (`src/profile.rs:100`): `presented` L123, `as_str` L131
  - `Percentiles` (`src/profile.rs:645`): `of` L655
  - `FrameReport` (`src/profile.rs:740`): `from_stats` L742
- `impl Trait for Type`:
  - `fmt::Display for FrameReport` (`src/profile.rs:821`): `fmt`
- Phụ thuộc: `text`, `time`
- Được dùng bởi: `gpu`, `headless`, `offscreen`, `platform`, `runtime`
- Test đơn vị trong module (`#[test]`): 12
- Test tích hợp (`tests/`):
  - `api_hygiene.rs` (theo import; 18 test)
  - `headless.rs` (theo import; 8 test)
  - `lifecycle.rs` (theo import; 5 test)
  - `offscreen.rs` (theo import; 30 test)

## resource

- Hiển thị: `mod` (nội bộ)
- Trách nhiệm: Kế toán tài nguyên GPU/CPU của một bộ vẽ: ngân sách, bộ đếm bỏ/chẩn đoán, số liệu công khai. Chỉ chứa dữ liệu và phép tính thuần (không gọi wgpu), để test trực tiếp; đồ họa ở `gpu/`.
- Tệp:
  - `src/resource/ledger.rs`: Sổ byte duy nhất của một bộ vẽ (ADR 0015 QĐ-4): tầng 1 và tầng 3, một đường cấp, chỗ tạm RAII, một vòng đời giải phóng.
  - `src/resource/ledger/tests.rs` (test-only): (test đơn vị)
  - `src/resource/mod.rs`: (gốc module, mô tả ở trên)
  - `src/resource/table.rs`: Bảng tay cầm có thế hệ dùng chung cho tài nguyên của một bộ vẽ (ADR 0015 QĐ-2).
  - `src/resource/table/tests.rs` (test-only): (test đơn vị)
- API (mục `pub` cấp tệp gốc `src/resource/mod.rs`):
  - struct: `Accounting` [L302](../crates/macon-engine/src/resource/mod.rs#L302), `Demand` [L321](../crates/macon-engine/src/resource/mod.rs#L321), `Diagnostics` [L116](../crates/macon-engine/src/resource/mod.rs#L116), `GpuHealth` [L234](../crates/macon-engine/src/resource/mod.rs#L234), `ResourceBudget` [L58](../crates/macon-engine/src/resource/mod.rs#L58), `ResourceStats` [L174](../crates/macon-engine/src/resource/mod.rs#L174)
  - enum: `Admission` [L340](../crates/macon-engine/src/resource/mod.rs#L340)
  - fn: `admission_calls` [L475](../crates/macon-engine/src/resource/mod.rs#L475) (test-only), `surface_bytes_estimate` [L205](../crates/macon-engine/src/resource/mod.rs#L205)
  - const: `BYTES_PER_QUAD` [L19](../crates/macon-engine/src/resource/mod.rs#L19), `FLOATS_PER_QUAD` [L17](../crates/macon-engine/src/resource/mod.rs#L17)
  - mod: `ledger` [L11](../crates/macon-engine/src/resource/mod.rs#L11), `table` [L13](../crates/macon-engine/src/resource/mod.rs#L13)
- Re-export ở lib.rs: `Diagnostics`, `ResourceBudget`, `ResourceStats`
- Phương thức (`impl Type`):
  - `ResourceKind` (`src/resource/ledger.rs:179`): `index` L193, `ladder_step` L208
  - `EngineCache` (`src/resource/ledger.rs:225`): `new` L227, `same` L232, `quota` L237
  - `ResourceId` (`src/resource/ledger.rs:278`): `placeholder` L282
  - `Refusal` (`src/resource/ledger.rs:341`): `to_error` L343
  - `ReserveRequest` (`src/resource/ledger.rs:372`): `new` L374, `with_cpu_scratch` L385
  - `ReleaseTicket` (`src/resource/ledger.rs:402`): `id` L404
  - `Eviction` (`src/resource/ledger.rs:425`): `id` L427
  - `ResourceLedger` (`src/resource/ledger.rs:1010`): `new` L1013, `id` L1046, `budget` L1051, `set_budget` L1057, `apply_budget` L1063, `try_reserve` L1074, `epoch` L1099, `touch` L1104, `begin_release` L1118, `confirm_released` L1132, `accepts` L1140, `note_completed` L1146, `complete_up_to` L1151, `maintain` L1158, `trim_cache` L1168, `held_cache` L1189, `device_lost` L1198, `set_max_entries` L1209 (test-only), `take_evictions` L1215, `held` L1220, `reserved` L1225, `pending_release` L1230, `used` L1235, `snapshot` L1240
  - `ResourceGrant` (`src/resource/ledger.rs:1308`): `gpu_bytes` L1324, `cpu_scratch_bytes` L1329, `soft_quota_bytes` L1334, `release_scratch` L1339, `object_created` L1351, `abort_before_object` L1359
  - `HeldGrant` (`src/resource/ledger.rs:1390`): `gpu_bytes` L1392, `cpu_scratch_bytes` L1397, `soft_quota_bytes` L1402, `release_scratch` L1407, `commit` L1414, `begin_release` L1421
  - `ResourceBudget` (`src/resource/mod.rs:65`): `new` L75, `with_max_gpu_bytes` L84, `with_max_cpu_bytes` L91
  - `GpuHealth` (`src/resource/mod.rs:240`): `record_lost` L248, `on_lost` L263, `is_lost` L274, `lost_message` L279, `record_uncaptured` L287, `uncaptured_count` L294
  - `Demand` (`src/resource/mod.rs:328`): `instance` L330
  - `Accounting` (`src/resource/mod.rs:353`): `admission` L363, `checked_admission` L384, `gpu_short` L405, `fits` L412, `headroom` L436, `headroom_split` L444, `gpu_over_budget` L456, `clear_reservations` L461
  - `ResourceTable` (`src/resource/table.rs:116`): `new` L118, `set_max_occupied` L133 (test-only), `context` L138, `len` L143, `is_empty` L148, `slot_count` L153, `last_revision` L158, `reserve_revision` L172, `set_last_revision` L183 (test-only), `is_full` L189, `reserve_slot` L195, `reserve_guarded` L221, `insert_reserved` L246, `cancel_reservation` L266, `retire_reserved` L282, `insert` L301, `get` L333, `get_mut` L338, `revision` L343, `bump_revision` L349, `remove` L361, `iter` L380
  - `ReservedSlot` (`src/resource/table.rs:406`): `insert` L408
- `impl Trait for Type`:
  - `fmt::Debug for EngineCache` (`src/resource/ledger.rs:242`): `fmt`
  - `Evictable for NoPins` (`src/resource/ledger.rs:302`): `can_evict`
  - `Evictable for F` (`src/resource/ledger.rs:308`): `can_evict`
  - `fmt::Debug for ResourceLedger` (`src/resource/ledger.rs:998`): `fmt`
  - `fmt::Debug for ResourceGrant` (`src/resource/ledger.rs:1302`): `fmt`
  - `Drop for ResourceGrant` (`src/resource/ledger.rs:1366`): `drop`
  - `fmt::Debug for HeldGrant` (`src/resource/ledger.rs:1384`): `fmt`
  - `Default for ResourceBudget` (`src/resource/mod.rs:97`): `default`
  - `Drop for ReservedSlot` (`src/resource/table.rs:416`): `drop`
- Phụ thuộc: `error`, `memory`
- Được dùng bởi: `gpu`, `graphics`, `headless`, `offscreen`, `platform`, `runtime`
- Test đơn vị trong module (`#[test]`): 58
- Test tích hợp (`tests/`):
  - `resource_snapshot.rs` (theo tên; 3 test)
  - `api_hygiene.rs` (theo import; 18 test)
  - `budget.rs` (theo import; 10 test)
  - `budget_final.rs` (theo import; 4 test)
  - `budget_peak.rs` (theo import; 1 test)
  - `budget_slots.rs` (theo import; 1 test)
  - `budget_total.rs` (theo import; 3 test)
  - `lifecycle.rs` (theo import; 5 test)
  - `qa_p5_budget.rs` (theo import; 4 test)
  - `text_color.rs` (theo import; 18 test)

## runtime

- Hiển thị: `mod` (nội bộ)
- Trách nhiệm: Runtime dùng chung cho mọi backend (cửa sổ winit, headless): hẹn giờ, vòng lặp, input. Không biết `winit`/`wgpu`. Đồng hồ và `Instant` nằm ở module lá `crate::time` (ADR 0018 QĐ-2) để `profile`, mà runtime dùng, cũng lấy được mà không tạo vòng phụ thuộc.
- Tệp:
  - `src/runtime/clipboard.rs`: Clipboard văn bản (ADR 0016 QĐ-8): kiểu lỗi, giới hạn byte, cổng cử chỉ người dùng + focus và logic áp lệnh sau `App::event`. Hàm thuần, không biết `winit` hay clipboard của hệ điều hành: phần gọi OS nằm ở `platform`, headless dùng clipboard trong bộ nhớ, nên mọi quy tắc test được trên mọi nền.
  - `src/runtime/conformance.rs` (test-only): App và chuỗi sự kiện chuẩn dùng chung cho test "đường cửa sổ mô phỏng" và "headless" nhận cùng một chuỗi sự kiện.
  - `src/runtime/context.rs`: `Context`: công cụ ứng dụng dùng trong `App::event`. Không biết `winit`.
  - `src/runtime/event.rs`: Sự kiện nền tảng theo kiểu của Macon, `App` và cấu hình cửa sổ. Không biết `winit`.
  - `src/runtime/frame.rs`: Kết quả của MỘT khung vẽ (kiểu dữ liệu thuần, không biết wgpu): runtime báo cho ứng dụng bằng `PlatformEvent::Frame`; phép ánh xạ từ kết quả GPU nằm ở `gpu/frame.rs`.
  - `src/runtime/input.rs`: Input thô theo kiểu của Macon (không lộ `winit`). Vị trí và delta cuộn tính bằng dp.
  - `src/runtime/loop_state.rs`: Trạng thái vòng lặp (khi nào xin khung mới), lệnh của ứng dụng và hẹn giờ đến hạn. Không biết `winit`: test bằng bộ đếm khung mà không cần cửa sổ.
  - `src/runtime/mod.rs`: (gốc module, mô tả ở trên)
  - `src/runtime/scheduler.rs`: Hẹn giờ một lần theo deadline. Thuần `std`, không biết winit; chỉ dùng trong luồng vòng lặp.
  - `src/runtime/title.rs`: Tiêu đề cửa sổ: lọc chuỗi không tin cậy và quyết định "đổi thì áp". Hàm thuần, không biết `winit`, nên test không cần cửa sổ.
  - `src/runtime/window.rs`: Khung cửa sổ và lệnh cửa sổ do ứng dụng gửi (thanh tiêu đề tự vẽ). Không biết `winit`.
- API (mục `pub` cấp tệp gốc `src/runtime/mod.rs`):
  - mod: `clipboard` [L5](../crates/macon-engine/src/runtime/mod.rs#L5), `conformance` [L7](../crates/macon-engine/src/runtime/mod.rs#L7) (test-only), `context` [L8](../crates/macon-engine/src/runtime/mod.rs#L8), `event` [L9](../crates/macon-engine/src/runtime/mod.rs#L9), `frame` [L10](../crates/macon-engine/src/runtime/mod.rs#L10), `input` [L11](../crates/macon-engine/src/runtime/mod.rs#L11), `loop_state` [L12](../crates/macon-engine/src/runtime/mod.rs#L12), `scheduler` [L13](../crates/macon-engine/src/runtime/mod.rs#L13), `title` [L14](../crates/macon-engine/src/runtime/mod.rs#L14), `window` [L15](../crates/macon-engine/src/runtime/mod.rs#L15)
- Re-export ở lib.rs: `FrameOutcome`, `RetryReason`, `clipboard`, `input`, `scheduler`
- Phương thức (`impl Type`):
  - `EventOrigin` (`src/runtime/clipboard.rs:160`): `of` L162
  - `Context` (`src/runtime/context.rs:39`): `new` L41, `into_commands` L62
  - `Context` (`src/runtime/context.rs:67`): `request_redraw` L69, `proxy` L74, `request_redraw_after` L80, `request_redraw_at` L85, `set_timer_after` L90, `set_timer_at` L95, `cancel_timer` L100, `set_redraw_mode` L105, `resource_stats` L112, `set_budget` L119, `frame_stats` L129, `frame_attempt_id` L137, `set_profile_level` L143, `exit` L148, `draw` L156, `clear` L161, `set_cursor` L166, `set_title` L182, `window_command` L191, `set_ime_cursor_area` L201, `set_ime_allowed` L231, `set_clipboard_text` L251, `request_clipboard_text` L317, `measure_text` L322, `load_font` L336, `font_by_name` L343, `system_font` L378, `is_monospace` L384, `set_generic` L390, `set_font_config` L396, `text_generation` L425, `register_cache` L524, `unregister_cache` L530, `set_cache_weight` L536, `try_reserve` L541, `release` L546, `report_cache` L551, `cache_quota` L556, `memory_profile` L561, `set_memory_profile` L569, `memory_pressure` L574, `memory_stats` L579
  - `WindowConfig` (`src/runtime/event.rs:58`): `new` L71, `with_title` L82, `with_size` L89, `with_msaa` L109, `with_frame` L125
  - `PlatformEvent` (`src/runtime/event.rs:378`): `key` L422, `key_with_physical` L456, `with_text` L495
  - `FrameOutcome` (`src/runtime/frame.rs:50`): `wants_redraw` L52, `into_failure` L57, `should_report` L62
  - `PhysicalKey` (`src/runtime/input.rs:515`): `us_layout_for_char` L519, `for_named` L580, `guess_from_logical` L635
  - `TextDedup` (`src/runtime/input.rs:723`): `accept_key` L724, `accept_ime` L728, `key_released` L733, `may_drop_key_text` L740
  - `LoopState` (`src/runtime/loop_state.rs:51`): `apply` L54, `admit_redraw` L75, `has_exited` L84, `is_continuous` L88, `wants_continuous_frame` L92, `set_surface_stalled` L96, `set_occluded` L102, `set_minimized` L113, `memory_pressure` L128, `hidden_wakeup` L141, `alarm_deadline` L151, `sync_hidden` L190
  - `Scheduler` (`src/runtime/scheduler.rs:30`): `new` L32, `after` L37, `at` L45, `cancel` L59, `next_deadline` L78, `peek` L84, `pop_next` L95, `issued` L103, `take_due` L108, `len` L125, `is_empty` L130
  - `Timers` (`src/runtime/scheduler.rs:158`): `after` L159, `at` L170, `cancel` L176, `next_deadline` L181, `peek` L186, `pop_next` L191, `issued` L197, `take_due` L201
  - `Proxy` (`src/runtime/scheduler.rs:253`): `new` L254, `wake` L279, `request_redraw` L284, `device_lost` L289, `take` L294, `close` L304
  - `WindowCommand` (`src/runtime/window.rs:72`): `show_menu` L83
- `impl Trait for Type`:
  - `fmt::Display for ClipboardError` (`src/runtime/clipboard.rs:81`): `fmt`
  - `std::error::Error for ClipboardError` (`src/runtime/clipboard.rs:99`): (không có `fn`)
  - `ClipboardBackend for MemoryClipboard` (`src/runtime/clipboard.rs:125`): `get_text`, `set_text`
  - `fmt::Debug for PendingWrite` (`src/runtime/clipboard.rs:140`): `fmt`
  - `std::fmt::Debug for Proxy` (`src/runtime/scheduler.rs:239`): `fmt`
- Phụ thuộc: `display_list`, `error`, `geometry`, `graphics`, `memory`, `profile`, `resource`, `text`, `time`
- Được dùng bởi: `gpu`, `headless`, `platform`
- Test đơn vị trong module (`#[test]`): 54
- Test tích hợp (`tests/`):
  - `api_hygiene.rs` (theo import; 18 test)
  - `headless.rs` (theo import; 8 test)
  - `headless_clipboard.rs` (theo import; 7 test)
  - `headless_script.rs` (theo import; 9 test)

## text

- Hiển thị: `pub mod`
- Trách nhiệm: Đo và dàn chữ bằng cosmic-text. Kiểu của cosmic-text không lộ ra ngoài module này và `render`.
- Tệp:
  - `examples/term_grid_bench/workload.rs` (test-only): Tải giả lập lưới terminal cho `term_grid_bench`: chỉ dùng `std`, tất định (không ngẫu nhiên thật).
  - `src/text/bench_draw.rs` (test-only): Bench CPU của đường VẼ chữ (`spans_for_draw` + `layout_spans`, đúng như bộ vẽ GPU gọi) trên tải lưới terminal của ví dụ `term_grid_bench`, ở scale tuỳ ý (API công khai chỉ dàn ở scale 1).
  - `src/text/cache.rs`: Bộ nhớ đệm các bố cục đã shape: LRU bảng băm (vùng chính) cộng vùng thử nhỏ cho chuỗi thấy lần đầu khi đã đầy; giới hạn tổng theo số mục và theo byte thật; tra cứu không cấp phát. Gắn sổ cái bộ nhớ (ADR 0017 QĐ-12) thì đặt trước byte trước khi lưu mục, tự đuổi LRU khi bị từ chối, và vẫn bị từ chối thì không lưu.
  - `src/text/cache_tests.rs` (test-only): Test bộ nhớ đệm layout: tương đương hành vi bản cũ (`Vec` tuyến tính), LRU, giới hạn byte, khoá, vùng thử và bộ lọc "đã thấy" chống chuỗi dùng một lần.
  - `src/text/caret.rs`: Caret, hit test và vùng chọn tính từ glyph đã dàn của một `TextLayout` (cosmic-text không có caret theo affinity dùng được, xem `docs/research/e6-spike.md`).
  - `src/text/color.rs`: Nhận biết glyph màu mà backend (swash) KHÔNG vẽ được: COLR v1 và SVG. Swash chỉ hỗ trợ COLR v0, CBDT/sbix (bitmap); với COLR v1/SVG nó trả ảnh mặt nạ của glyph nền (hoặc rỗng), tức là một hình đơn sắc sai, im lặng. Ta tự đọc hai bảng (chỉ đọc, kiểm biên, không `unsafe`) để biết glyph có thuộc COLR v1 / SVG không, và đếm chúng là "không hỗ trợ" thay vì vẽ sai.
  - `src/text/fallback.rs`: Danh sách font dự phòng của app và bảng tên họ font dùng chung.
  - `src/text/font.rs`: Nạp font, họ generic, cấu hình font và ngân sách byte font.
  - `src/text/footprint.rs`: Kế toán bộ nhớ THẬT của một bố cục chữ (ADR 0017 QĐ-13): cộng dung lượng các vùng nhớ bố cục giữ, đọc từ chính dữ liệu (dung lượng `Vec` của dòng, glyph đã shape, glyph đã dàn, điểm dừng caret, độ dài chuỗi), cộng phần đầu `Arc` và một phụ phí cố định mỗi khối cấp phát.
  - `src/text/generation_tests.rs` (test-only): Test thế hệ chữ (`TextSystem::generation`, E-TEXTGEN): tăng đơn điệu, tăng đúng ở các điểm đổi font, không tăng khi chỉ đo/vẽ/đổi scale/đuổi cache, và đột biến (bỏ một điểm tăng) làm test đỏ.
  - `src/text/layout.rs`: Bố cục chữ: span, lỗi, `TextLayout` và các đường đo/dàn (có bộ nhớ đệm).
  - `src/text/mod.rs`: (gốc module, mô tả ở trên)
  - `src/text/raster.rs`: Glyph đã dàn và rasterize glyph (swash).
  - `src/text/report.rs`: Báo cáo glyph (thiếu/dự phòng) và bộ đếm của hệ thống chữ.
  - `src/text/shaping.rs`: Shaping (cosmic-text): dựng `Buffer` từ văn bản, kiểu và span.
  - `src/text/style.rs`: Kiểu chữ và quy đổi cỡ chữ (dp).
  - `src/text/tests.rs` (test-only): (test đơn vị)
- API (mục `pub` cấp tệp gốc `src/text/mod.rs`):
  - struct: `TextSystem` [L39](../crates/macon-engine/src/text/mod.rs#L39)
  - `pub use`: `Affinity` [L24](../crates/macon-engine/src/text/mod.rs#L24), `CaretPosition` [L24](../crates/macon-engine/src/text/mod.rs#L24), `DEFAULT_MAX_FONT_BYTES` [L26](../crates/macon-engine/src/text/mod.rs#L26), `FontConfig` [L26](../crates/macon-engine/src/text/mod.rs#L26), `FontFamily` [L26](../crates/macon-engine/src/text/mod.rs#L26), `FontId` [L26](../crates/macon-engine/src/text/mod.rs#L26), `FontMode` [L26](../crates/macon-engine/src/text/mod.rs#L26), `FontStyle` [L32](../crates/macon-engine/src/text/mod.rs#L32), `FontWeight` [L32](../crates/macon-engine/src/text/mod.rs#L32), `GlyphReport` [L31](../crates/macon-engine/src/text/mod.rs#L31), `MAX_FONTS` [L26](../crates/macon-engine/src/text/mod.rs#L26), `MAX_FONT_DP` [L32](../crates/macon-engine/src/text/mod.rs#L32), `Span` [L28](../crates/macon-engine/src/text/mod.rs#L28), `TextLayout` [L28](../crates/macon-engine/src/text/mod.rs#L28), `TextLayoutError` [L28](../crates/macon-engine/src/text/mod.rs#L28), `TextStats` [L31](../crates/macon-engine/src/text/mod.rs#L31), `TextStyle` [L32](../crates/macon-engine/src/text/mod.rs#L32)
- Phương thức (`impl Type`):
  - `TextLayout` (`src/text/caret.rs:228`): `caret_rect` L303, `hit_test` L337, `selection_rects` L398
  - `FontConfig` (`src/text/font.rs:94`): `with_fallback` L97, `with_mode` L104
  - `TextSystem` (`src/text/font.rs:147`): `load_font` L157, `system_font` L225, `is_monospace` L282, `font_by_name` L294, `set_generic` L328, `set_font_config` L364, `font_config` L398, `set_font_byte_budget` L404, `font_byte_budget` L416
  - `Span` (`src/text/layout.rs:31`): `new` L33, `with_size` L43, `with_color` L50
  - `TextLayout` (`src/text/layout.rs:134`): `glyph_report` L136, `size` L141, `line_count` L146
  - `TextSystem` (`src/text/layout.rs:278`): `measure` L285, `layout_text` L429
  - `TextSystem` (`src/text/mod.rs:72`): `new` L97, `deterministic` L114, `with_font_data` L130
  - `TextSystem` (`src/text/report.rs:51`): `stats` L53, `validate` L63
  - `TextStyle` (`src/text/style.rs:27`): `new` L29, `with_max_width` L39, `with_family` L46, `wrapped` L54, `family` L61
  - `FontWeight` (`src/text/style.rs:74`): `new` L100, `value` L111
- `impl Trait for Type`:
  - `Hasher for FxHasher` (`src/text/cache.rs:70`): `write`, `write_u8`, `write_u32`, `write_u64`, `write_usize`, `finish`
  - `Hasher for PassThrough` (`src/text/cache.rs:111`): `write`, `write_u64`, `finish`
  - `Default for ScanResistantCache` (`src/text/cache.rs:631`): `default`
  - `Fallback for AppFallback` (`src/text/fallback.rs:22`): `common_fallback`, `forbidden_fallback`, `script_fallback`
  - `fmt::Display for TextLayoutError` (`src/text/layout.rs:83`): `fmt`
  - `std::error::Error for TextLayoutError` (`src/text/layout.rs:98`): (không có `fn`)
- Phụ thuộc: `error`, `geometry`, `memory`, `text_index`
- Được dùng bởi: `display_list`, `gpu`, `headless`, `offscreen`, `platform`, `profile`, `runtime`
- Test đơn vị trong module (`#[test]`): 101
- Test tích hợp (`tests/`):
  - `text_bidi.rs` (theo tên; 12 test)
  - `text_bidi_marks.rs` (theo tên; 4 test)
  - `text_caret.rs` (theo tên; 15 test)
  - `text_cjk.rs` (theo tên; 5 test)
  - `text_color.rs` (theo tên; 18 test)
  - `text_layout.rs` (theo tên; 12 test)
  - `text_line_breaks.rs` (theo tên; 6 test)
  - `text_pin.rs` (theo tên; 1 test)
  - `text_rtl_golden.rs` (theo tên; 2 test)
  - `text_scripts.rs` (theo tên; 7 test)
  - `text_spans_render.rs` (theo tên; 1 test)
  - `text_system_font.rs` (theo tên; 4 test)
  - `alpha_pixels.rs` (theo import; 11 test)
  - `budget.rs` (theo import; 10 test)
  - `budget_peak.rs` (theo import; 1 test)
  - `clip.rs` (theo import; 11 test)
  - `font_resolution.rs` (theo import; 24 test)
  - `hardening_repro.rs` (theo import; 16 test)
  - `hardening_repro2.rs` (theo import; 10 test)
  - `lifecycle.rs` (theo import; 5 test)
  - `limits.rs` (theo import; 6 test)
  - `offscreen.rs` (theo import; 30 test)
  - `qa_p5_budget.rs` (theo import; 4 test)
  - `resource_snapshot.rs` (theo import; 3 test)
  - `viewport_text.rs` (theo import; 4 test)

## text_index

- Hiển thị: `pub mod`
- Trách nhiệm: Chỉ số trong chuỗi: UTF-8 byte offset là chỉ số chuẩn (chuỗi do UI giữ); các hàm ở đây kiểm ranh giới ký tự/grapheme (UAX #29) và đổi qua lại giữa byte, char, grapheme và UTF-16.
- Tệp: `src/text_index.rs`
- API (mục `pub` cấp tệp gốc `src/text_index.rs`):
  - enum: `Direction` [L40](../crates/macon-engine/src/text_index.rs#L40), `TextIndexError` [L14](../crates/macon-engine/src/text_index.rs#L14)
  - fn: `byte_to_char` [L132](../crates/macon-engine/src/text_index.rs#L132), `byte_to_grapheme` [L150](../crates/macon-engine/src/text_index.rs#L150), `byte_to_utf16` [L168](../crates/macon-engine/src/text_index.rs#L168), `char_to_byte` [L138](../crates/macon-engine/src/text_index.rs#L138), `check_char_boundary` [L48](../crates/macon-engine/src/text_index.rs#L48), `check_grapheme_boundary` [L59](../crates/macon-engine/src/text_index.rs#L59), `grapheme_count` [L127](../crates/macon-engine/src/text_index.rs#L127), `grapheme_to_byte` [L156](../crates/macon-engine/src/text_index.rs#L156), `is_grapheme_boundary` [L73](../crates/macon-engine/src/text_index.rs#L73), `next_grapheme` [L83](../crates/macon-engine/src/text_index.rs#L83), `prev_grapheme` [L94](../crates/macon-engine/src/text_index.rs#L94), `utf16_to_byte` [L174](../crates/macon-engine/src/text_index.rs#L174), `word_boundary` [L105](../crates/macon-engine/src/text_index.rs#L105)
- `impl Trait for Type`:
  - `fmt::Display for TextIndexError` (`src/text_index.rs:25`): `fmt`
  - `std::error::Error for TextIndexError` (`src/text_index.rs:36`): (không có `fn`)
- Phụ thuộc: (không module nào trong crate)
- Được dùng bởi: `text`
- Test đơn vị trong module (`#[test]`): 0
- Test tích hợp (`tests/`):
  - `text_index.rs` (theo tên; 9 test)
  - `text_bidi.rs` (theo import; 12 test)
  - `text_bidi_marks.rs` (theo import; 4 test)
  - `text_caret.rs` (theo import; 15 test)
  - `text_cjk.rs` (theo import; 5 test)
  - `text_line_breaks.rs` (theo import; 6 test)
  - `text_scripts.rs` (theo import; 7 test)

## time

- Hiển thị: `pub mod`
- Trách nhiệm: Đồng hồ cho vòng lặp và scheduler. Thuần `std` (cộng `web-time` trên `wasm32`), không biết winit.
- Tệp: `src/time.rs`
- API (mục `pub` cấp tệp gốc `src/time.rs`):
  - struct: `ManualClock` [L40](../crates/macon-engine/src/time.rs#L40), `SystemClock` [L30](../crates/macon-engine/src/time.rs#L30)
  - trait: `Clock` [L23](../crates/macon-engine/src/time.rs#L23)
  - `pub use`: `Instant` [L16](../crates/macon-engine/src/time.rs#L16), `Instant` [L20](../crates/macon-engine/src/time.rs#L20)
- Phương thức (`impl Type`):
  - `ManualClock` (`src/time.rs:45`): `new` L47, `advance` L55
- `impl Trait for Type`:
  - `Clock for SystemClock` (`src/time.rs:32`): `now`
  - `Default for ManualClock` (`src/time.rs:60`): `default`
  - `Clock for ManualClock` (`src/time.rs:66`): `now`
- Phụ thuộc: (không module nào trong crate)
- Được dùng bởi: `gpu`, `headless`, `offscreen`, `platform`, `profile`, `runtime`
- Test đơn vị trong module (`#[test]`): 4
- Test tích hợp (`tests/`): (không có tệp ghép theo tên hay import)

## Shader (WGSL)

Mọi tệp `.wgsl` dưới `src/`. Mô tả: đoạn đầu chú thích `//` đầu tệp. Điểm vào: hàm ngay sau `@vertex`, `@fragment` hoặc `@compute`. Dùng bởi: mỗi `include_str!` trỏ tới tệp (đường dẫn tính từ tệp `.rs` chứa nó), kèm `fn`/`const` bao quanh; một module shader có thể ghép nhiều tệp (`concat!`).

- [`src/gpu/blit.wgsl`](../crates/macon-engine/src/gpu/blit.wgsl): Ghép texture viewport lên khung: quad 1:1, lấy mẫu RGBA. Mọi giá trị ở pixel vật lý.
  - Điểm vào: `vs_main` (vertex, L25), `fs_main` (fragment, L37)
  - Dùng bởi (`include_str!`): `src/gpu/targets.rs:144` `TargetPool::ensure_pipeline`; `src/gpu/pipeline_tests.rs:284` `pipelines_in_pass` (test-only)
- [`src/gpu/paint_rect.wgsl`](../crates/macon-engine/src/gpu/paint_rect.wgsl): Hình chữ nhật tô gradient (WP-GRAD). Ghép SAU `rect.wgsl` trong cùng module (`pipeline.rs`): dùng lại `CORNERS` và `rounded_box_distance`. WP-GRAD không đổi `rect.wgsl` và pipeline màu đặc; issue #131 sau đó đổi `fs_main` của `rect.wgsl` (toạ độ từ tâm pixel), không đổi hai mục dùng lại này.
  - Điểm vào: `vs_paint` (vertex, L33), `fs_paint` (fragment, L104)
  - Dùng bởi (`include_str!`): `src/gpu/pipeline.rs:169` `PAINT_RECT_WGSL`; `src/gpu/pipeline.rs:229` `PATH_WGSL`; `src/gpu/pipeline.rs:459` `paint_fragment_reads_no_interpolated_varying` (test-only)
- [`src/gpu/path.wgsl`](../crates/macon-engine/src/gpu/path.wgsl): Path 2D (WP-PATH b3). Ghép SAU `rect.wgsl` và `paint_rect.wgsl` trong cùng module (`pipeline.rs`): dùng lại `paint_words` (buffer paint của lớp, cùng layout bind group với pipeline gradient) và `paint_f32`.
  - Điểm vào: `vs_path` (vertex, L24), `fs_path` (fragment, L32)
  - Dùng bởi (`include_str!`): `src/gpu/pipeline.rs:230` `PATH_WGSL`
- [`src/gpu/rect.wgsl`](../crates/macon-engine/src/gpu/rect.wgsl): Hình chữ nhật bo góc + viền bằng khoảng cách có dấu (SDF). Mọi giá trị ở pixel vật lý.
  - Điểm vào: `vs_main` (vertex, L25), `fs_main` (fragment, L46)
  - Dùng bởi (`include_str!`): `src/gpu/pipeline.rs:107` `create_rect_pipeline`; `src/gpu/pipeline.rs:169` `PAINT_RECT_WGSL`; `src/gpu/pipeline.rs:228` `PATH_WGSL`; `src/gpu/pipeline.rs:291` `SHADOW_WGSL`; `src/damage/tests.rs:56` `rect_raster_quad_matches_the_shader_expansion` (test-only); `src/gpu/pipeline.rs:487` `rect_fragment_reads_no_interpolated_varying` (test-only)
- [`src/gpu/shadow.wgsl`](../crates/macon-engine/src/gpu/shadow.wgsl): Bóng giải tích của hình chữ nhật bo góc (WP-SHADOW). Ghép SAU `rect.wgsl` trong cùng module (`pipeline.rs`): dùng lại `CORNERS` và `rounded_box_distance`. WP-SHADOW không đổi `rect.wgsl` và pipeline màu đặc; issue #131 sau đó đổi `fs_main` của `rect.wgsl` (toạ độ từ tâm pixel), không đổi hai mục dùng lại này. Thuật toán và ngữ nghĩa: `gpu/shadow.rs`; mô hình CPU cùng phép, cùng thứ tự: `gpu/shadow/model.rs`. Mọi giá trị ở pixel vật lý. Chỉ + - * / sqrt abs min max clamp select: không exp/sin/cos.
  - Điểm vào: `vs_shadow` (vertex, L34), `fs_shadow` (fragment, L136)
  - Dùng bởi (`include_str!`): `src/gpu/pipeline.rs:291` `SHADOW_WGSL`; `src/gpu/pipeline.rs:515` `shadow_fragment_reads_no_interpolated_varying` (test-only); `src/gpu/shadow/tests.rs:972` `segment_count_is_the_smallest_that_meets_the_budget` (test-only)
- [`src/gpu/text.wgsl`](../crates/macon-engine/src/gpu/text.wgsl): Glyph: quad có mặt nạ alpha từ atlas R8. Mọi giá trị ở pixel vật lý.
  - Điểm vào: `vs_main` (vertex, L25), `fs_main` (fragment, L37)
  - Dùng bởi (`include_str!`): `src/gpu/text_render.rs:244` `TextRenderer::ensure_pipelines`; `src/gpu/pipeline_tests.rs:268` `pipelines_in_pass` (test-only)
- [`src/gpu/text_color.wgsl`](../crates/macon-engine/src/gpu/text_color.wgsl): Glyph màu: quad lấy mẫu atlas RGBA8 (đã nhân alpha TRONG sRGB mã hoá, KHÔNG phải định dạng *Srgb). Bỏ nhân (`rgb / a`, sRGB mã hoá) → giải mã sRGB → nhân alpha trong không gian tuyến tính: đầu ra premultiplied tuyến tính như mọi shader khác (blend premultiplied). `color.a` là độ mờ của màu chữ (rgb bị bỏ qua).
  - Điểm vào: `vs_main` (vertex, L28), `fs_main` (fragment, L46)
  - Dùng bởi (`include_str!`): `src/gpu/text_render.rs:254` `TextRenderer::ensure_pipelines`; `src/gpu/pipeline_tests.rs:276` `pipelines_in_pass` (test-only)
- [`src/gpu/unpremultiply.wgsl`](../crates/macon-engine/src/gpu/unpremultiply.wgsl): Pass cuối của bề mặt `PostMultiplied` (ADR 0015 QĐ-8): đọc khung premultiplied tuyến tính từ đích trung gian (cùng định dạng với bề mặt), chia RGB cho alpha TRONG không gian tuyến tính rồi ghi lên bề mặt; với định dạng *Srgb, `textureLoad` giải mã và phần cứng mã hoá sRGB khi ghi (sau phép chia). `α = 0` ⇒ RGB = 0. Một tam giác phủ cả đích, pixel 1:1, không trộn.
  - Điểm vào: `vs_main` (vertex, L9), `fs_main` (fragment, L17)
  - Dùng bởi (`include_str!`): `src/gpu/unpremultiply.rs:73` `PostMultipliedOutput::new`

## Test tích hợp không ghép được với module nào

- `packaging.rs` (1 test)
