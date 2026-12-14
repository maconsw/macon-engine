# E-D1: segment và damage phía CPU (chỉ báo)

ADR 0017 QĐ-7, QĐ-8, QĐ-10, mục 7.5 hàng E-D1. WP đầu của chuỗi damage engine (E-D1 → E-D2 → E-D3 →
E-D4/E-D5). E-D1 thêm `Primitive::Segment`, tính damage theo segment và CHỈ BÁO nó qua `FrameStats`:
cách vẽ không đổi, mọi khung vẫn vẽ toàn bộ, ảnh/golden/headless không đổi.

## 1. API (cộng thêm, không phá API)

```rust
// display_list
pub struct SegmentKey(pub u64);                 // Copy, Eq, Hash, Ord
pub struct SegmentPrimitive { .. }              // trường riêng
impl SegmentPrimitive {
    pub fn new(key: SegmentKey, content: impl Into<Arc<DisplayList>>) -> Self;
    pub fn key(&self) -> SegmentKey;
    pub fn content(&self) -> &Arc<DisplayList>;
}
pub enum Primitive { .., Segment(SegmentPrimitive) }   // enum đã #[non_exhaustive]
impl DisplayList {
    pub fn push_segment(&mut self, segment: SegmentPrimitive);
    pub fn iter_flat(&self) -> impl Iterator<Item = &Primitive>;
}
// profile::FrameStats (struct đã #[non_exhaustive])
pub full_redraw: bool, pub damage_rects: u32, pub damage_px: u64, pub duplicate_segment_keys: u32,
```

- Bậc ổn định: repo không có quy ước bậc ổn định; như E-TEXTGEN, không đánh dấu.
- `SegmentPrimitive: PartialEq` là `key` bằng nhau và (cùng con trỏ `Arc` hoặc nội dung `==`).
- `iter_flat` không đệ quy (ngăn xếp iterator), không bao giờ trả `Segment`; nhóm clip và viewport trả
  nguyên khối như `iter()`, nên mã duyệt cũ chỉ cần đổi `iter()` thành `iter_flat()` để giữ ngữ nghĩa
  clip (Q5 của chủ dự án). Test: `iter_flat_walks_through_nested_segments_but_not_into_clips` (gồm chuỗi
  2 000 tầng), và `offscreen_segments_render_like_flat_list` (ảnh GPU của list có segment giống từng byte
  ảnh của bản trải phẳng dựng bằng `iter_flat`, 10 cảnh ngẫu nhiên có segment lồng, trong clip, trong
  viewport).
- Thay đổi hành vi nhỏ (QĐ-10): viewport lồng trong viewport vẫn bị bỏ qua nhưng nay đếm ở
  `Diagnostics::viewports_skipped`, mỗi lần vẽ một lần. Test: `tests/offscreen.rs`
  `nested_viewport_is_ignored_and_repeated_frames_reuse_textures` (1 rồi 21) và
  `tests/resource_snapshot.rs` `fixed_scene_stats_are_pinned` (xem mục 7 về test này trên Linux).

## 2. Quyết định

- **Một định nghĩa biên.** Biên pixel của mọi quad (hình, glyph, blit viewport) đi qua MỘT hàm,
  `damage::quad_box` (`floor`/`ceil`, nới `PAD_PX` = 1 px mỗi phía, cắt theo scissor; toạ độ không hữu
  hạn thì cả vùng clip; rộng/cao `<= 0` thì không có). Biên một lệnh chữ là hợp các quad glyph qua MỘT
  hàm, `damage::add_glyph_ink`. Quad của hình là quad GPU thật sự rasterize, `rect_raster_quad` (nới
  `RECT_AA_PX` = 1 px như `rect.wgsl`; test `rect_raster_quad_matches_the_shader_expansion` đọc chính
  shader). Quad glyph do `text_render::glyph_quad` tính, dùng chung cho instance ghi lên GPU và cho biên.
  Bộ vẽ gọi các hàm này NGAY TRONG lượt dựng instance (`gpu/draw.rs::add_list`), nên biên là biên quad đã
  phát, không phải hộp bố cục.
- **Mức.** Gốc list và nội dung mỗi segment là một mức. Nhóm clip không tạo mức (lệnh và segment trong
  clip thuộc mức chứa nhóm clip). Viewport là khối nguyên (QĐ-10): nội dung viewport (kể cả segment bên
  trong) không ghi damage; viewport so `==` như một lệnh rời, biên là quad blit.
- **Phần rời.** Phần rời của một mức (mọi lệnh không thuộc segment con, kể cả cấu trúc clip) so bằng
  `==` (`loose_eq`, bỏ segment ở mọi tầng clip). Khác thì damage = biên phần rời cũ ∪ mới. Biên phần rời
  của một mức là MỘT hộp bao (thô, xem giới hạn).
- **Ghép segment.** Cùng dãy khoá theo đúng thứ tự: ghép theo vị trí (đúng cả khi khoá trùng). Khác: ghép
  theo khoá (bảng băm), segment ngoài dãy con tăng dài nhất của vị trí cũ tính là "đổi thứ tự". Cặp cùng
  khoá: khác clip, dời vị trí so với phần rời (chỉ xét khi phần rời bằng nhau), hoặc đổi thứ tự thì
  damage = biên cũ ∪ mới cả segment; cùng con trỏ hoặc `==` thì không; còn lại so tiếp bên trong.
- **Bản ghi.** Vec phẳng thứ tự trước (`Node`: khoá, `Arc` nội dung giữ sống để so con trỏ an toàn,
  clip, vị trí, biên phần rời, biên nhánh, chỉ số cuối nhánh) + bộ khung phần rời của gốc. Vec được dùng
  lại giữa các khung.
- **Mức đo.** Chỉ ghi ở `ProfileLevel` khác `Off`. Lần thử ở `Off` bỏ bản ghi, nên lần ghi kế tiếp là
  toàn khung (`First`). Thời gian damage nằm trong `encode_ns`.
- **Thêm so với ADR:** điều kiện `Dropped` (khung NÀY có primitive bị bỏ vì ngân sách). Việc bỏ phụ thuộc
  trạng thái ngoài list (ngân sách, byte đang giữ), nên phần list không đổi vẫn có thể vẽ khác khung
  trước. ADR chỉ nêu "khung trước bị bỏ primitive" (`PreviousDropped`).
- **Không làm ở E-D1:** gộp hình (E-D2; `damage_rects` là số hình chưa gộp, có thể chồng nhau), vẽ một
  phần, "mất device" và `T_partial` (E-D3/E-D4).

## 3. Bảng điều kiện → damage → test

Test CPU ở `src/gpu/damage_tests.rs` (trừ khi ghi khác); test GPU ở `src/offscreen.rs` (tên
`offscreen_*`, chạy với `MACON_REQUIRE_GPU=1`). `damage_px` kỳ vọng ở đích 100x100, `scale` 1, hình 20x20
nguyên: biên 24x24 = 576 px.

| Điều kiện | Damage | Test |
|---|---|---|
| Không đổi (cùng `Arc`) | 0 | `diff_table_…` "không đổi" |
| Dựng lại, nội dung y hệt (`Arc` mới) | 0 | `diff_table_…` "dựng lại cùng nội dung" |
| Thêm segment | biên mới của segment (576) | `diff_table_…` "thêm segment" |
| Xoá segment | biên cũ (576) | `diff_table_…` "xoá segment" |
| Đổi lệnh trong segment | phần rời của segment, cũ ∪ mới (576; dời: 1 152) | `diff_table_…` "đổi màu", "dời" |
| Đổi thứ tự (hai segment chồng nhau) | segment ngoài dãy tăng, cũ ∪ mới (576) | `diff_table_…` "đổi thứ tự" |
| Lồng: chỉ segment trong cùng đổi | chỉ mức trong cùng (576) | `diff_table_…` "lồng" |
| Đổi clip chứa segment | cũ ∪ mới cả segment (484) | `diff_table_…` "đổi clip" |
| Segment dời so với phần rời | cũ ∪ mới cả segment (576) | `diff_table_…` "dời segment so với phần rời" |
| Phần rời đổi | hộp bao phần rời của mức, cũ ∪ mới (3 456) | `diff_table_…` "phần rời đổi" |
| Viewport (kể cả segment bên trong) đổi | quad blit cũ ∪ mới (704) | `diff_table_…` "segment trong viewport" |
| Segment trong clip nằm ngoài khung | 0 | `diff_table_…` "segment trong clip ngoài khung" |
| Khoá trùng, dãy khoá giữ nguyên | ghép vị trí, damage thường (576) | `diff_table_…` "khoá trùng…" |
| Chữ | hợp quad glyph đã phát; chữ toàn khoảng trắng: 0 | `text_damage_is_the_glyph_ink` |
| Khung đầu; lần ghi đầu sau `Off` | toàn khung `First` | `renderer_reported_events_force_full_frames` (`damage/tests.rs`), `offscreen_damage_dropped_…` |
| Đổi cỡ đích | toàn khung `Resized` | `environment_changes_…`, mô hình ngẫu nhiên |
| Đổi `scale_factor` | toàn khung `Scale` | `environment_changes_…`, mô hình ngẫu nhiên |
| Đổi màu xoá | toàn khung `Clear` | `environment_changes_…`, mô hình ngẫu nhiên |
| `TextSystem` khác, có/không có `TextSystem` | toàn khung `TextGeneration` | `environment_changes_…`, mô hình ngẫu nhiên |
| Thế hệ chữ đổi (`load_font`) | toàn khung `TextGeneration` | `environment_changes_…` "thế hệ chữ đổi" |
| Atlas glyph bị xoá đầu khung / đầy giữa khung | toàn khung `Atlas` | `renderer_reported_events_…` (mức tracker) |
| Khung này bỏ primitive (ngân sách) | toàn khung `Dropped` | `offscreen_damage_dropped_primitives_force_full_frames` (GPU), `renderer_reported_events_…` |
| Khung trước bỏ primitive hoặc atlas đầy | toàn khung `PreviousDropped` | như trên |
| Khoá trùng khi dãy khoá đổi | toàn khung `DuplicateKeys`, đếm `duplicate_segment_keys` | `duplicate_keys_force_a_full_frame_…` |
| Nhiều điều kiện cùng lúc | lý do theo thứ tự ưu tiên của `FullReason` | `environment_changes_…` hai hàng "ưu tiên", `renderer_reported_events_…` |
| Mất device | chưa áp dụng (E-D3/E-D4) | — |

`FrameStats` báo đúng damage của bộ vẽ: `offscreen_damage_covers_changed_pixels` so `full_redraw`,
`damage_rects`, `damage_px` với damage bên trong ở mọi khung.

## 4. Mô hình tham chiếu ngẫu nhiên và đột biến

- **Cảnh.** `damage/model.rs`: PRNG splitmix64 tự viết, hạt cố định. Cây lệnh gồm hình (bo góc, viền),
  chữ (tiếng Việt, dấu chồng, chữ trống), viewport (có viewport lồng và segment bên trong), nhóm clip,
  segment lồng tới 3 tầng. Đột biến: thêm, xoá, đổi chỗ, đổi lệnh (màu, dời 1 dp, lệnh mới), đổi clip,
  dựng lại `Arc` với nội dung y hệt, giữ nguyên. Segment không bị sửa giữ `Arc` cũ như lớp UI có cache.
- **Bộ vẽ CPU.** `gpu/damage_tests.rs::Walk` đi đúng đường của `add_list` và gọi cùng các hàm hình học.
  Test GPU kiểm điều này: damage của bộ vẽ GPU BẰNG ĐÚNG damage của mô hình ở mọi khung
  (`offscreen_damage_covers_changed_pixels`).
- **Oracle "lưới ô".** Mỗi pixel giữ mã băm của nền (màu xoá) gập với mã từng lệnh phủ nó theo thứ tự vẽ.
  Mã lệnh gồm primitive, `scale` và (chữ, viewport) danh tính hệ thống chữ. Pixel khác mã giữa hai khung
  phải nằm trong damage; khác cỡ đích thì damage phải là toàn khung. `damage_px` phải bằng số pixel của
  hợp các hình (đếm từng pixel).
- **Kết quả** (`random_scenes_damage_covers_every_changed_cell`, 48 hạt × 30 bước, kiểm cả lý do toàn
  khung đúng bảng và KHÔNG toàn khung khi môi trường giữ nguyên): 1 440 khung, 1 062 khung đi đường diff,
  252 khung diff có pixel đổi; 7 627 524 pixel đổi, damage cộng 15 219 955 pixel (khoảng 2 lần số pixel đổi).
- **Đột biến** (hook `cfg(test)` theo luồng trong `damage.rs`), mỗi cái làm oracle đỏ:

| Đột biến | Bảng tất định | Mô hình ngẫu nhiên (lỗi đầu tiên) |
|---|---|---|
| Bỏ biên cũ trong "cũ ∪ mới" | `dropping_old_bounds_or_glyph_ink_…` (dời) | hạt 0 bước 3 (xoá): pixel (14, 47) ngoài damage |
| Bỏ biên glyph | `dropping_old_bounds_or_glyph_ink_…` (chữ dời 1 dp) | hạt 2 bước 14 (thêm): pixel (139, 121) |
| Bỏ `Resized` | `environment_changes_…` | hạt 0 bước 12: đổi cỡ mà không toàn khung |
| Bỏ `Scale` | `environment_changes_…` | hạt 0 bước 26: pixel (77, 32) |
| Bỏ `Clear` | `environment_changes_…` | hạt 0 bước 6: pixel (0, 0) |
| Bỏ `TextGeneration` | `environment_changes_…` (hệ thống khác và `load_font`) | hạt 0 bước 25: pixel (98, 34) |
| Bỏ `Atlas`, bỏ `Dropped` | `ignoring_a_full_condition_is_visible` (mức tracker: khung không còn toàn khung; oracle không mô hình hoá việc bỏ primitive) | — |

## 5. Đo

`damage_bench` (`#[ignore]`), home1 (Linux), `cargo test --release -p macon-engine --lib --locked
damage_bench -- --ignored --nocapture`, 201 khung đo sau 10 khung khởi động, một luồng. Mỗi segment một
hình 8x8 trên đích 1920x1080, root dựng lại mỗi khung ngoài phần đo. "Chỉ duyệt" là cùng lượt duyệt và
hình học nhưng không ghi damage. "Phần damage" = (duyệt có ghi + `finish`) − chỉ duyệt, lấy p50 của hiệu
từng khung. Đơn vị ms.

| Segment | Khung | Duyệt + damage p50 | p95 | Chỉ duyệt p50 | Phần damage p50 | Trong đó `finish` p50 | Byte bản ghi/segment |
|---:|---|---:|---:|---:|---:|---:|---:|
| 100 | không đổi | 0,0294 | 0,0370 | 0,0179 | 0,0115 | 0,0037 | 184 |
| 100 | đổi 1 | 0,0300 | 0,0302 | 0,0180 | 0,0120 | 0,0043 | 184 |
| 100 | đổi 10% | 0,0315 | 0,0316 | 0,0180 | 0,0134 | 0,0057 | 184 |
| 1 000 | không đổi | 0,3223 | 0,3283 | 0,1957 | 0,1267 | 0,0545 | 147 |
| 1 000 | đổi 1 | 0,3230 | 0,3276 | 0,1958 | 0,1271 | 0,0555 | 147 |
| 1 000 | đổi 10% | 0,2271 | 0,2538 | 0,1228 | 0,1045 | 0,0522 | 147 |
| 10 000 | không đổi | 2,1676 | 2,2583 | 1,2101 | 0,9610 | 0,3952 | 235 |
| 10 000 | đổi 1 | 2,1674 | 2,3091 | 1,2000 | 0,9681 | 0,3996 | 235 |
| 10 000 | đổi 10% | 2,4194 | 2,5710 | 1,2245 | 1,2242 | 0,6635 | 235 |

- **Ngân sách 0,2 ms p50 (10 000 segment, khung không đổi): KHÔNG ĐẠT.** Phần damage là 0,96 ms, khoảng
  96 ns mỗi segment; với 100 segment (vừa cache) vẫn khoảng 115 ns mỗi segment, nên chi phí nằm ở việc làm
  trên mỗi segment chứ không phải băng thông bộ nhớ: khoảng 60% là ghi bản ghi trong lượt duyệt (đẩy
  `Node` 144 B và mức mở, tăng đếm `Arc`, gộp biên), khoảng 40% là `finish` (hai lượt đọc hai bản ghi, so
  phần rời của gốc, huỷ bản ghi cũ: giảm đếm `Arc`). Số giữa hai lần chạy lệch tới khoảng 30% (lần chạy
  trước: 1 000 segment không đổi 0,2158 ms tổng, 10 000 segment 0,84 ms phần damage).
- Hướng để đạt: không dựng lại bản ghi của nhánh không đổi. Segment trùng con trỏ với node cũ ở cùng vị
  trí thì dùng lại nguyên nhánh node cũ (chuyển, không tăng/giảm đếm `Arc`) và bỏ qua mọi lời gọi ghi bên
  trong nhánh. Ở E-D3 (vẽ một phần), nhánh không đổi cũng không cần duyệt để vẽ. Cần quyết định của
  PM/chủ dự án: làm ở E-D1 hay gộp vào E-D3.
- **Bộ nhớ:** O(số segment). Một `Node` 144 B; số byte/segment ở bảng gồm phần dư dung lượng của `Vec`
  (tối đa gấp đôi). Test: `record_memory_is_linear_in_segments` (1 000 và 10 000 segment, byte/segment
  lệch không quá 2 lần). Thêm bộ khung phần rời của gốc (theo số lệnh rời của gốc).
- Mức `Off` không tốn gì (không ghi, không tính).

## 6. Giới hạn

- Biên phần rời của một mức là một hộp bao: đổi một hình rời có thể báo cả vùng bao mọi hình rời của
  mức (bảng: 3 456 px cho một hình 576 px). Ứng dụng muốn damage hẹp thì bọc phần hay đổi vào segment.
- Hình damage chưa gộp, có thể chồng nhau (`damage_rects` lớn hơn cần); `damage_px` đếm hợp nên không
  đếm trùng.
- Khoá trùng chỉ phát hiện khi phải ghép theo khoá; ghép theo khoá dùng bảng băm (cấp phát) và dãy con
  tăng dài nhất O(n log n).
- So `==` nội dung khi `Arc` khác nhau là so sâu: lớp UI nên giữ nguyên `Arc` của nhánh không đổi.
- Lồng segment rất sâu (hàng nghìn tầng) có thể tràn stack khi vẽ, so, chép hay huỷ list (ghi ở doc
  `SegmentPrimitive`).
- Oracle mô hình hoá điều kiện môi trường và nội dung list, KHÔNG mô hình hoá việc bỏ primitive vì ngân
  sách hay atlas đầy (hai đường này kiểm ở mức tracker và bằng một test GPU cho `Dropped`).

## 7. Đã chạy / chưa kiểm

- home1 (Linux, lavapipe): `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D
  warnings`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`, `python3
  tools/check_boundaries.py`, `cargo test --workspace --locked --no-fail-fast -- --skip offscreen_`: xanh
  trừ `resource_snapshot::fixed_scene_stats_are_pinned`, test lỗi sẵn trên Linux (cả trên `main`): nó
  dừng ở `glyph_cache_entries == 10` (phụ thuộc font hệ thống), TRƯỚC assert `viewports_skipped` mới, nên
  assert mới này chưa chạy trên Linux; đường đó được `tests/offscreen.rs` kiểm.
- home1, `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- offscreen_`: 5 test xanh, gồm
  `offscreen_damage_covers_changed_pixels`, `offscreen_damage_dropped_primitives_force_full_frames`,
  `offscreen_segments_render_like_flat_list`.
- Golden và ví dụ headless không đổi: không có ảnh golden nào được ghi lại; các test golden trong lượt
  test workspace ở trên vẫn xanh; `cargo run -p macon-engine --locked --example runtime_headless --
  --software --check` in `CHECK OK: 62 khung khớp ảnh dựng trực tiếp`.
- **Chờ chạy:** đường cửa sổ thật (`gpu/surface.rs` gọi cùng `Gpu::draw`, nên `Context::frame_stats()`
  có damage, nhưng chưa chạy trên cửa sổ thật); Windows và GPU phần cứng; atlas đầy trên GPU thật
  (`Atlas` chỉ kiểm ở mức tracker).
- Test GPU damage nằm trong unit test của crate (tên `offscreen_*`) chứ không ở `tests/`, vì thêm test
  tích hợp GPU phải sửa `GPU_TESTS` trong `.github` (WP này không được đổi `.github`). Hệ quả: lượt CI chạy
  `cargo test --workspace` chạy chúng như test thường (thiếu adapter thì in `SKIPPED`).

## 8. Báo PM

- Ngân sách hiệu năng 10 000 segment chưa đạt (0,96 ms so với 0,2 ms); hướng sửa ở mục 5, cần quyết định
  làm ở E-D1 hay E-D3.
- Thêm điều kiện toàn khung `Dropped` ngoài bảng ADR (mục 2).
- Biên phần rời theo hộp bao mỗi mức (mục 6): E-D2 có thể tách theo lệnh nếu số đo cho thấy cần.
