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
- **Bản ghi.** Kho node dùng lại giữa các khung (`Node`: `Arc` nội dung giữ sống để so con trỏ an
  toàn, clip, biên phần rời, biên nhánh, danh sách con) + mỗi mức một danh sách `Child` (khoá, chỉ số
  node, vị trí so với phần rời, cờ "đã dùng lại") + bộ khung phần rời của gốc.
- **Dùng lại nhánh không đổi (sửa Codex e-d1-r1).** Lúc `enter`, segment cùng khoá, cùng con trỏ `Arc`
  và cùng clip với segment cũ ở cùng vị trí (mức cũ tương ứng, xét 2 segment kế tiếp) thì cả nhánh node
  cũ được chuyển sang bản ghi mới: không ghi lại lệnh nào bên trong, không tính biên, không chép node,
  không tăng/giảm đếm `Arc`; `enter` trả `false` và bộ vẽ vẽ nhánh đó với `records_damage = false`. Chỉ
  bật khi môi trường khung (`FrameEnv`: cỡ, scale, màu xoá, hệ thống/thế hệ chữ) giữ nguyên VÀ khung
  trước không bỏ primitive (ngân sách, atlas): khi đó biên của một nhánh chỉ phụ thuộc nội dung và clip;
  bản ghi của khung bỏ primitive có thể thiếu biên phần bị bỏ nên không bao giờ được dùng lại. Nhánh dùng
  lại là CÙNG node ở hai bản ghi, nên phép so cuối khung coi nó không đổi (trừ khi dời vị trí hay đổi thứ
  tự: vẫn cũ ∪ mới). Cuối khung, node cũ không được dùng lại trả về kho (giảm đếm `Arc`).
- **Mức đo.** Chỉ ghi ở `ProfileLevel` khác `Off`. Ở `Off` bộ vẽ không tính gì cho damage: không
  `quad_box`, không biên glyph (`queue_text(.., record_ink = false)`), không mã hệ thống chữ, không đọc bộ
  đếm "đã bỏ"; chỉ còn `forget()` (xoá bản ghi đã rỗng) mỗi khung và một phép kiểm cờ mỗi lệnh. Test:
  `offscreen_profile_off_computes_no_damage_geometry` (bộ đếm `cfg(test)` số lần gọi `quad_box`, kể cả qua
  `add_glyph_ink`: 0 sau 20 khung ở `Off` với chữ, viewport, clip, segment; > 0 ở `Counters`). Lần thử ở
  `Off` bỏ bản ghi, nên lần ghi kế tiếp là toàn khung (`First`). Thời gian damage nằm trong `encode_ns`.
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
| Không đổi (cùng `Arc`) | 0; nhánh dùng lại nguyên, không ghi bên trong | `diff_table_…` "không đổi", `reusing_a_branch_…` |
| Cùng `Arc` nhưng clip tại chỗ đặt đổi | không dùng lại; cũ ∪ mới (484) | `reusing_a_branch_requires_the_same_clip` |
| Nhánh ghi ở khung bỏ primitive | không dùng lại ở khung sau; ghi lại biên thật | `branches_recorded_in_a_dropped_frame_are_never_reused` (`damage/tests.rs`) |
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
  Các số này GIỐNG HỆT trước khi có dùng lại nhánh.
- **Dùng lại nhánh so với không dùng lại.** Cùng test chạy song song một mô hình thứ hai trên bản sao
  `fresh_arcs` của mỗi list (mọi segment, kể cả trong clip và segment lồng, có `Arc` nội dung mới bằng
  `==`, nên không nhánh nào dùng lại được và damage đi đường ghi/so đầy đủ): damage (lý do, từng hình,
  `px`, số khoá trùng) bằng nhau ở MỌI khung; mô hình thứ hai không dùng lại nhánh nào. Có 1 255 nhánh
  được dùng lại, trong đó nhánh chứa chữ 409, clip 440, viewport 379 (viewport có viewport lồng 103),
  segment lồng 379; test đòi mỗi loại > 0. Trên GPU, `offscreen_damage_covers_changed_pixels` đòi bộ vẽ
  có dùng lại nhánh và số nhánh dùng lại bằng đúng của mô hình (ngoài damage bằng nhau ở mọi khung).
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
| Dùng lại nhánh vô điều kiện (cả khi môi trường đổi hoặc khung trước bỏ primitive) | `branches_recorded_in_a_dropped_frame_…` (biên thiếu lọt sang khung sau: damage chỉ còn biên mới) | hạt 15 bước 5 (xoá): pixel (185, 29) |
| Dùng lại nhánh dù clip đổi | `reusing_a_branch_requires_the_same_clip` (oracle đỏ) | KHÔNG bắt được trong 48 hạt × 30 bước (ca hiếm), nên kiểm bằng bảng tất định |

## 5. Đo

`damage_bench` (`#[ignore]`), home1 (Linux), `cargo test --release -p macon-engine --lib --locked
damage_bench -- --ignored --nocapture`, 5 lần chạy (5 tiến trình), mỗi lần 201 khung đo sau 10 khung khởi
động, một luồng. Mỗi segment một hình 8x8 trên đích 1920x1080, root dựng lại mỗi khung ngoài phần đo.
"Phần damage" = (lượt duyệt có ghi + `finish`) − lượt duyệt không ghi trên cùng list, phân vị của hiệu
từng khung. Hai cách đo trong cùng lần chạy, mỗi cách một tracker: **lạnh** (cách của lần đo đầu: list
vừa chép, lượt có ghi chạy trước) và **nóng** (sau đó, hai lượt đổi thứ tự luân phiên). Hai cách cho
cùng số ở bản mới (lệch < 0,005 ms), nên chênh lệch không đến từ cache của list. "Trước" là commit
`7b45f36` chạy CÙNG hàm bench (chép vào bản sao chỉ để đo, không commit), cùng máy, ngay trước "sau".
Đơn vị ms; khoảng là min–max của 5 lần chạy.

| Segment | Khung | Trước: damage p50 (nóng) | Sau: damage p50 (nóng) | Sau: p95 (nóng) | Sau: p50 (lạnh) | Sau: `finish` p50 | Sau: byte bản ghi/segment |
|---:|---|---:|---:|---:|---:|---:|---:|
| 100 | không đổi | 0,0090–0,0100 | 0,0038–0,0042 | 0,0041–0,0069 | 0,0038–0,0043 | 0,0009–0,0010 | 245 |
| 100 | đổi 1 | 0,0076–0,0105 | 0,0041–0,0056 | 0,0044–0,0057 | 0,0037–0,0052 | 0,0012–0,0018 | 245 |
| 100 | đổi 10% | 0,0078–0,0120 | 0,0050–0,0078 | 0,0053–0,0081 | 0,0050–0,0078 | 0,0021–0,0037 | 245 |
| 1 000 | không đổi | 0,0755–0,0787 | 0,0245–0,0256 | 0,0388–0,0424 | 0,0252–0,0257 | 0,0065–0,0067 | 196 |
| 1 000 | đổi 1 | 0,0755–0,0773 | 0,0247–0,0264 | 0,0272–0,0610 | 0,0249–0,0269 | 0,0070–0,0074 | 196 |
| 1 000 | đổi 10% | 0,0873–0,0915 | 0,0436–0,0474 | 0,0591–0,0676 | 0,0438–0,0477 | 0,0202–0,0233 | 344 |
| 10 000 | không đổi | 0,8027–0,8208 | **0,2417–0,2562** | 0,2987–0,3336 | 0,2420–0,2573 | 0,0668–0,0695 | 314 |
| 10 000 | đổi 1 | 0,7977–0,8180 | 0,2442–0,2475 | 0,3224–0,3931 | 0,2453–0,2481 | 0,0684–0,0687 | 314 |
| 10 000 | đổi 10% | 1,0368–1,0643 | 0,5680–0,5767 | 0,6480–0,7670 | 0,5685–0,5877 | 0,3355–0,3360 | 314 |

- Trước, cách lạnh (cách của số 0,96 ms trong bản báo cáo đầu): 10 000 segment không đổi 0,833–0,910 ms
  (lần chạy bench cũ khác: 0,890–1,016 ms). Sau, cách lạnh: 0,242–0,257 ms. Giảm khoảng 3,3 lần.
- "Chỉ duyệt" (lượt duyệt không ghi) ở bản mới nhỏ hơn bản cũ (10 000 segment: 0,94–1,11 ms so với
  1,13–1,27 ms) vì lượt không ghi nay không còn tính biên quad (mục 2, "Mức đo"); với khung không đổi bản
  mới không tính biên nào, nên so "phần damage" giữa hai bản là công bằng cho hàng "không đổi".
- **Ngân sách 0,2 ms p50 (10 000 segment, khung không đổi, mức `Counters`): VẪN KHÔNG ĐẠT.** Sau tối ưu:
  0,242–0,256 ms p50 (p95 0,299–0,334 ms), khoảng 24 ns mỗi segment. Ngân sách không được nới.
- **Nguyên nhân còn lại** (ước lượng từ các cột, chưa chạy profiler): khoảng 0,067 ms là `finish` (một lượt
  ghép theo vị trí trên 10 000 cặp mục `Child`, một lượt trên danh sách cũ để trả node về kho, `loose_eq`
  của gốc vẫn quét 10 000 primitive của gốc để so phần rời, đổi Vec); khoảng 0,175 ms (khoảng 17 ns mỗi
  segment) nằm trong lượt duyệt, ở `enter` của mỗi segment: tìm segment cũ cùng vị trí, đọc node trong kho
  (144 B: con trỏ nội dung, clip, biên), đánh dấu mục cũ, đẩy mục `Child` 24 B mới, gộp biên vào mức cha.
  Chi phí tuyến tính theo số segment ở MỨC GỐC dù không nhánh nào đổi, vì gốc được dựng lại mỗi khung
  nên mỗi segment con của gốc vẫn phải được ghép một lần. Các hướng chưa làm: thu nhỏ node/mục (toạ độ
  `i32`, đặt con trỏ nội dung, clip, biên ngay trong mục `Child` để khỏi đọc kho), bỏ lượt `loose_eq` của
  gốc khi gốc không có lệnh rời; ước lượng mỗi hướng bớt vài ns mỗi segment, chưa chắc đủ về 0,2 ms.
- Đã thử trong WP này: đánh dấu "đã dùng lại" trên mục `Child` thay vì trên node và gộp lượt kiểm khoá
  với lượt ghép: `finish` 0,106 → 0,067 ms, tổng chỉ bớt khoảng 0,01–0,02 ms (lượt duyệt tăng nhẹ vì ghi
  cờ vào danh sách cũ).
- **Mức `Off`:** không tính biên nào (mục 2); phần còn lại là `forget()` mỗi khung: 19–36 ns p50 (cột
  "Off: forget" của bench), cộng một phép kiểm cờ mỗi lệnh.
- **Bộ nhớ:** O(số segment). Một `Node` 144 B trong kho, một mục `Child` 24 B ở danh sách của mức cha (gốc
  có hai danh sách luân phiên: bản ghi và bản đang dựng); số byte/segment ở bảng gồm phần dư dung lượng
  của các `Vec` (tối đa gấp đôi), nên lớn hơn bản trước (10 000 segment: 314 so với 235). Test:
  `record_memory_is_linear_in_segments` (1 000 và 10 000 segment, byte/segment lệch không quá 2 lần).

## 6. Giới hạn

- Biên phần rời của một mức là một hộp bao: đổi một hình rời có thể báo cả vùng bao mọi hình rời của
  mức (bảng: 3 456 px cho một hình 576 px). Ứng dụng muốn damage hẹp thì bọc phần hay đổi vào segment.
- Hình damage chưa gộp, có thể chồng nhau (`damage_rects` lớn hơn cần); `damage_px` đếm hợp nên không
  đếm trùng.
- Khoá trùng chỉ phát hiện khi phải ghép theo khoá; ghép theo khoá dùng bảng băm (cấp phát) và dãy con
  tăng dài nhất O(n log n).
- So `==` nội dung khi `Arc` khác nhau là so sâu: lớp UI nên giữ nguyên `Arc` của nhánh không đổi
  (cũng là điều kiện để nhánh được dùng lại).
- Dùng lại nhánh tìm segment cũ theo vị trí, xét 2 segment kế tiếp: chèn ở giữa hoặc xoá 1 segment vẫn
  dùng lại được phần sau; xoá nhiều segment liền nhau hay đổi thứ tự thì phần sau của mức đó không được
  dùng lại (damage vẫn đúng, chỉ chậm hơn). Sau khung đổi môi trường hoặc khung bỏ primitive, khung kế
  tiếp ghi lại toàn bộ (không dùng lại).
- Lồng segment rất sâu (hàng nghìn tầng) có thể tràn stack khi vẽ, so, chép hay huỷ list (ghi ở doc
  `SegmentPrimitive`).
- Oracle mô hình hoá điều kiện môi trường và nội dung list, KHÔNG mô hình hoá việc bỏ primitive vì ngân
  sách hay atlas đầy (hai đường này kiểm ở mức tracker và bằng một test GPU cho `Dropped`).

## 7. Đã chạy / chưa kiểm

- home1 (Linux, lavapipe), sau sửa Codex e-d1-r1: `cargo fmt --check && cargo clippy --workspace
  --all-targets --locked -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
  --locked && cargo test --workspace --locked -- --skip fixed_scene_stats_are_pinned && python3
  tools/check_boundaries.py`: xanh (lib 540 test qua, 5 bỏ qua có chủ đích; mọi tệp test tích hợp xanh;
  ranh giới OK). `fixed_scene_stats_are_pinned` vẫn lỗi sẵn trên Linux (cả trên `main`) ở
  `glyph_cache_entries` (9 thay vì 10, font hệ thống). Assert `viewports_skipped` đã tách khỏi nó sang
  test riêng không có chữ `nested_viewport_is_counted_once_per_frame` (`tests/resource_snapshot.rs`):
  xanh trên home1 với `MACON_REQUIRE_GPU=1`; `fixed_scene_stats_are_pinned` chỉ còn ghim "ngoài viewport
  lồng không gì bị bỏ".
- home1, `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- offscreen_`: xanh, gồm
  `offscreen_damage_covers_changed_pixels`, `offscreen_damage_dropped_primitives_force_full_frames`,
  `offscreen_segments_render_like_flat_list`, `offscreen_profile_off_computes_no_damage_geometry`.
- Watchdog: các test GPU damage gọi `render` nhiều lần, và đường đọc ảnh chờ GPU không hạn
  (`wait_indefinitely`). Không đổi hành vi sản phẩm: mỗi test giữ `gpu::test_watchdog()` (chỉ
  `cfg(test)`, luồng canh có hạn 300 s gồm cả thời gian chờ khoá GPU, quá hạn thì in `HANG: test GPU
  <tên> …` rồi `abort()`), dùng lại cơ chế `guarded` đã có test của `gpu::lock`.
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

- Ngân sách hiệu năng 10 000 segment VẪN CHƯA ĐẠT sau khi làm hướng PM chọn (dùng lại nhánh không đổi, ở
  E-D1): 0,242–0,256 ms p50, p95 0,299–0,334 ms (trước 0,80–0,82 ms cùng cách đo), so với 0,2 ms. Ngân sách
  không nới; số thật và nguyên nhân còn lại ở mục 5. Cần chủ dự án quyết định.
- Thêm điều kiện toàn khung `Dropped` ngoài bảng ADR (mục 2).
- Biên phần rời theo hộp bao mỗi mức (mục 6): E-D2 có thể tách theo lệnh nếu số đo cho thấy cần.

## Quyết định của PM về ngân sách (2026-12-14, sau Codex e-d1-r1 và e-d1-fix1)

- Ngân sách 0,2 ms p50 cho 10 000 segment không đổi là **con số PM đặt trong brief**, không nằm trong ADR 0017 (Codex đã chỉ ra). Sau tối ưu, đo trên home1: **0,242–0,256 ms p50** (trước 0,80–0,82 ms, nhanh gấp ba), p95 0,299–0,334 ms.
- **Kết luận: chưa đạt 0,2 ms, và PM KHÔNG sửa con số cho khớp.** Phần còn lại (khoảng 17 ns mỗi segment ở `enter` cộng khoảng 0,067 ms ở `finish`) là chi phí ghép mỗi segment ở GỐC: gốc `DisplayList` được dựng lại mỗi khung nên mỗi segment ở gốc vẫn phải được ghép một lần; đây là sàn của thiết kế E-D1 chỉ đọc danh sách phẳng.
- **Đề xuất chấp nhận mức 0,25 ms cho E-D1** (1,5% của khung 16,6 ms, chỉ ở mức `Counters`, không ảnh hưởng `Off`) vì: (a) ca đo là 10 000 segment ở một gốc, trường hợp xấu nhất; UI thật (U-P1) phát segment theo node và cache `Arc<DisplayList>` nên gốc nhỏ; (b) ở E-D3 (vẽ một phần) nhánh không đổi không cần duyệt để vẽ. **Chờ chủ dự án xác nhận chấp nhận hoặc yêu cầu thêm một vòng tối ưu** (các hướng còn lại ở mục 5: bỏ ghép gốc khi gốc không có lệnh rời, chia sẻ bản ghi gốc giữa các khung).
