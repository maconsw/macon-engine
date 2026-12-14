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
pub const MAX_SEGMENT_DEPTH: usize = 64;                // r3; r4: trần độ sâu lồng chung, kẹp lúc dựng
impl DisplayList {
    pub fn push_segment(&mut self, segment: SegmentPrimitive);
    pub fn iter_flat(&self) -> impl Iterator<Item = &Primitive>;
    pub fn depth(&self) -> usize;                       // sửa Codex e-d1-r4
}
// profile::FrameStats (struct đã #[non_exhaustive])
pub full_redraw: bool, pub damage_rects: u32, pub damage_px: u64, pub duplicate_segment_keys: u32,
// resource::Diagnostics (struct đã #[non_exhaustive]); r3 `segments_too_deep`, r4 đổi tên
pub nested_too_deep: u64,
```

- Bậc ổn định: repo không có quy ước bậc ổn định; như E-TEXTGEN, không đánh dấu.
- `SegmentPrimitive: PartialEq` là `key` bằng nhau và (cùng con trỏ `Arc` hoặc nội dung `==`).
- `iter_flat` không đệ quy (ngăn xếp iterator), không bao giờ trả `Segment`; nhóm clip và viewport trả
  nguyên khối như `iter()`, nên mã duyệt cũ chỉ cần đổi `iter()` thành `iter_flat()` để giữ ngữ nghĩa
  clip (Q5 của chủ dự án). Test: `iter_flat_walks_through_nested_segments_but_not_into_clips` (gồm phép
  thử dựng 2 000 tầng: list bị kẹp còn `MAX_SEGMENT_DEPTH` = 64 tầng và `iter_flat` duyệt
  `MAX_SEGMENT_DEPTH + 1` hình của cấu trúc đã kẹp), và `offscreen_segments_render_like_flat_list` (ảnh GPU của list có segment giống từng byte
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
- **Ghép segment.** Cùng dãy khoá theo đúng thứ tự: ghép theo vị trí. Khác: ghép theo khoá (bảng băm),
  segment ngoài dãy con tăng dài nhất của vị trí cũ tính là "đổi thứ tự". Cặp cùng khoá: khác clip, dời
  vị trí so với phần rời (chỉ xét khi phần rời bằng nhau), hoặc đổi thứ tự thì damage = biên cũ ∪ mới cả
  segment; cùng con trỏ hoặc `==` thì không; còn lại so tiếp bên trong. Cả hai cách ghép đều một-một
  (mỗi segment cũ ghép nhiều nhất một segment mới; khoá trùng: segment cùng khoá đến sau coi như chỉ có
  ở một khung), nên damage vẫn phủ pixel đổi cả khi khoá trùng; toàn khung vì khoá trùng do mục dưới quyết.
- **Khoá trùng (sửa Codex e-d1-r2).** Đúng hợp đồng QĐ-8: còn khoá trùng trong một mức thì khung đó toàn
  khung `DuplicateKeys` và đếm vào `duplicate_segment_keys`, ở MỌI khung, kể cả khi dãy khoá không đổi
  (trước đây đường ghép theo vị trí che mất) và khi khoá trùng nằm trong nhánh dùng lại. Một định nghĩa:
  `damage::duplicate_keys` (số segment của một mức có khoá đã gặp ở segment đứng trước nó trong cùng mức).
  Đếm lúc ghi, mỗi mức một lần khi đóng mức; mức giữ nguyên dãy khoá dùng lại số của khung trước (số này
  là hàm của riêng dãy khoá); nhánh dùng lại mang số của cả nhánh trong mục `Child`. `finish` cộng lại và
  quyết toàn khung ở một chỗ, trước khi dùng kết quả so. `duplicate_segment_keys` nay là số khoá trùng
  của list lần này (trước: chỉ khi phải ghép theo khoá, cộng cả khung trước), báo ở mọi khung có ghi.
  Không gồm segment trong nội dung viewport (khối nguyên, QĐ-10) và trong nhóm clip nằm hẳn ngoài đích
  (bộ vẽ bỏ qua, không vẽ gì).
- **Bản ghi.** Kho node dùng lại giữa các khung (`Node`: `Arc` nội dung giữ sống để so con trỏ an
  toàn, biên phần rời, biên nhánh, số khoá trùng của mức, danh sách con) + mảng tem "đã dùng lại ở khung
  N" song song với kho + mỗi mức một danh sách `Child` 48 B (khoá, địa chỉ nội dung, clip nén `[u32; 4]`,
  chỉ số node, vị trí so với phần rời, số khoá trùng của nhánh) + bộ khung phần rời của gốc.
- **Đường nhanh của gốc (sửa Codex e-d1-r2, mục 5).** Phép thử dùng lại chỉ ĐỌC mục `Child` cũ (địa chỉ
  nội dung và clip nằm ở đó, dấu "đã dùng lại" ghi vào mảng tem riêng), không đọc node, không làm bẩn bản
  ghi cũ. Mục gốc dùng lại đúng chỉ số và đúng vị trí cũ giống hệt mục cũ, nên gốc ghi "lười": chưa chép
  gì cho tới mục đầu tiên khác; gốc không đổi thì bản ghi mới GIỮ NGUYÊN danh sách cũ. `enter` ghi chỉ số
  các mục gốc không như vậy (`displaced`); `finish` chỉ so các mục đó khi gốc giữ độ dài (mục khác chắc
  chắn không damage, không phải trả node; bản debug kiểm điều này ở mọi khung), nên khung gốc không đổi
  không đọc lại hai danh sách gốc. Gốc không có lệnh rời ở cả hai khung thì khỏi quét list để so phần
  rời: bộ vẽ đã báo mọi lá (`leaf`) và nay báo cả mỗi nhóm clip (`clip_group`, gọi cả khi vùng giao rỗng)
  của mức đang ghi; bản debug kiểm điều này với chính list ở mọi khung. (Bản đầu của bước này đếm trong
  `DisplayList`, nhưng trường thêm làm mỗi nội dung segment lớn thêm 8 B và lượt duyệt KHÔNG ghi chậm
  thêm khoảng 0,027 ms ở 10 000 segment, cả ở mức `Off`; đã bỏ, xem mục 5.) Clip không nén được (toạ độ âm hoặc vượt
  `u32`; bộ vẽ không sinh) không bao giờ coi là bằng: không dùng lại, so như khác clip (thận trọng).
- **Dùng lại nhánh không đổi (sửa Codex e-d1-r1).** Lúc `enter`, segment cùng khoá, cùng con trỏ `Arc`
  và cùng clip với segment cũ ở cùng vị trí (mức cũ tương ứng, xét 2 segment kế tiếp) thì cả nhánh node
  cũ được chuyển sang bản ghi mới: không ghi lại lệnh nào bên trong, không tính biên, không chép node,
  không tăng/giảm đếm `Arc`; `enter` trả `false` và bộ vẽ vẽ nhánh đó với `records_damage = false`. Chỉ
  bật khi môi trường khung (`FrameEnv`: cỡ, scale, màu xoá, hệ thống/thế hệ chữ) giữ nguyên VÀ khung
  trước không bỏ primitive (ngân sách, atlas): khi đó biên của một nhánh chỉ phụ thuộc nội dung và clip;
  bản ghi của khung bỏ primitive có thể thiếu biên phần bị bỏ nên không bao giờ được dùng lại. Nhánh dùng
  lại là CÙNG node ở hai bản ghi, nên phép so cuối khung coi nó không đổi (trừ khi dời vị trí hay đổi thứ
  tự: vẫn cũ ∪ mới). Cuối khung, node cũ không được dùng lại trả về kho (giảm đếm `Arc`).
- **Trần độ sâu lồng, kẹp LÚC DỰNG (sửa Codex e-d1-r3, thiết kế lại ở r4 theo quy định PM).** r3 đặt
  trần `MAX_SEGMENT_DEPTH` = 64 ở BỘ VẼ (chỉ đếm segment, viewport tính lại từ 0) và vá từng phép duyệt
  (`Drop`, `PartialEq`, `has_text` không đệ quy); r4 tìm ra cùng lớp lỗi qua đường khác: `loose_skeleton`
  chép viewport bằng `derive(Clone)` đệ quy qua `Box<DisplayList>`, nên chuỗi viewport lồng sâu (hợp lệ,
  bộ vẽ chỉ vẽ một tầng) tràn stack ngay ở khung ghi damage đầu (tái hiện trên home1: chuỗi 200 000
  viewport, `loose_skeleton()` và `render(..)` ở mức mặc định đều "has overflowed its stack", SIGABRT).
  Nay là BẤT BIẾN CẤU TRÚC thay vì vá từng đường:
  - Một hằng, một quy tắc đếm: segment, nhóm clip và viewport đều là "lệnh lồng", TÍNH CHUNG; lệnh lồng
    nằm thẳng trong list có độ sâu 1, trong nội dung lệnh lồng độ sâu `d` có độ sâu `d + 1`; viewport KHÔNG
    tính lại từ 0. Điểm duy nhất định nghĩa: `Primitive::nesting`. Nhóm clip cũng được đếm (ngoài quy định
    PM "segment và viewport") vì `Clone`/`Debug`/`loose_skeleton`/`add_list` cũng đệ quy qua nhóm clip; nếu
    không đếm, đệ quy qua clip chỉ bị chặn bởi `MAX_CLIP_DEPTH` mỗi lớp viewport (16 × 65 tầng). Giới hạn
    riêng `MAX_CLIP_DEPTH` (từ chối khi dựng) giữ nguyên.
  - Mỗi `DisplayList` lưu `depth` (độ sâu lớn nhất, luôn `<= MAX_SEGMENT_DEPTH`) và `too_deep` (số lệnh bị
    kẹp khỏi chính list đó). `DisplayList::push` là đường DUY NHẤT thêm lệnh (mọi `push_*` gọi nó; không có
    `Extend`/`FromIterator`/`From`/deserialize; nội dung segment là `Arc` bất biến, nội dung clip riêng tư,
    nội dung viewport công khai nhưng mọi `DisplayList` đều giữ bất biến và chỉ vào list qua `push`). Lệnh
    vừa thêm làm list sâu hơn trần thì `limit_depth` bỏ mọi lệnh lồng bên trong nó ở độ sâu vượt trần (tính
    từ list đang dựng), cùng nội dung; mỗi lệnh bị bỏ cộng một vào `too_deep` của list chứa nó. List dựng
    từ dưới lên và "sâu hơn trần tính từ list con" kéo theo "sâu hơn trần tính từ mọi list chứa nó", nên kết
    quả đúng bằng "bỏ mọi lệnh lồng sâu hơn trần tính từ list được vẽ" (hành vi kẹp của r3, nay với quy tắc
    đếm chung), và tổng `too_deep` đúng bằng số lệnh lồng ngoài cùng vượt trần (lệnh bị bỏ trước đó nằm
    trong nhánh bị bỏ sau, số của nó mất theo). Kiểm bằng mô hình tham chiếu không kẹp (mục 4).
  - Segment có nội dung cần kẹp: `Arc::make_mut` (chép một tầng nếu `Arc` đang chia sẻ; chỗ khác dùng cùng
    `Arc` không đổi), nên nhánh chạm trần mất phần dùng lại của damage. Chi phí kẹp: chỉ đi vào nhánh có
    `depth` lưu sẵn lớn hơn phần còn lại của trần, đệ quy tối đa 64 tầng; list dưới trần chỉ thêm một phép
    so và một phép `max` mỗi `push`.
  - Bộ vẽ không còn kiểm độ sâu: `add_list` cộng `too_deep` của mỗi list nó duyệt vào
    `Diagnostics::nested_too_deep` (đổi tên từ `segments_too_deep` của r3, vì nay đếm cả nhóm clip và
    viewport), mỗi lần vẽ; viewport lồng trong viewport (bộ vẽ bỏ qua) không được đếm. Bộ đếm không vào
    `drop_mark` (tất định theo list, như r3). Mô hình `Walk` (test) bỏ kiểm độ sâu theo bộ vẽ.
  - `has_text` (kiểm "list có chữ mà thiếu `TextSystem`" của offscreen) không còn thấy chữ sâu hơn trần:
    phần đó đã bị kẹp khỏi list, nên bộ vẽ và `has_text` cùng thấy một list (sửa Codex e-d1-r4 (3); trước
    đó chữ chỉ nằm dưới trần làm `render(.., None)` trả `Error::Font` mà không vẽ gì và không đếm, tái hiện
    trên home1). Một khác biệt CÓ CHỦ ĐÍCH còn lại: chữ chỉ trong viewport lồng viewport (bộ vẽ bỏ qua)
    vẫn đòi `TextSystem`, theo hợp đồng có từ trước `tests/viewport_text.rs`
    `text_inside_nested_viewport_without_text_system_is_an_error` ("thiếu `TextSystem` phải báo lỗi ở mọi
    tầng"). Bản đầu của vòng này có bỏ qua cả phần đó; gate làm test này đỏ nên đã bỏ thay đổi ấy, chờ PM
    quyết nếu muốn đổi hợp đồng.
  - `Drop`/`PartialEq` viết tay (không đệ quy) của r3 giữ nguyên: không còn bắt buộc, nhưng rẻ và giữ huỷ
    list lớn không phụ thuộc trần.
  Lý do 64 và số đo stack: mục 5.

### Kiểm kê phép duyệt đệ quy trên `DisplayList` (sửa Codex e-d1-r4)

Mọi hàm duyệt/chép/so/huỷ/in đi vào nội dung lồng trong crate (`grep` `DisplayList`/`Primitive::` trên
`src/`; `profile`, `headless`, `runtime`, `platform`, `gpu/surface.rs` chỉ chuyển list, không duyệt; không
có hàm "encode" riêng, `encode_ns` là thời gian của `draw_layer`/`add_list`). "Bất biến" = độ sâu list
`<= MAX_SEGMENT_DEPTH` (kẹp lúc dựng), nên độ sâu đệ quy `<= 65` khung.

| Hàm | Đệ quy qua | Bị chặn bởi |
|---|---|---|
| `derive(Clone)` của `DisplayList`, `Primitive`, `ViewportPrimitive`, `ClipGroup` | viewport, nhóm clip (segment chỉ chép `Arc`) | bất biến |
| `derive(Debug)` của `DisplayList`, `Primitive`, `ViewportPrimitive`, `ClipGroup`, `SegmentPrimitive` | cả ba | bất biến |
| `Drop for DisplayList` | không đệ quy (ngăn xếp tự quản; `Arc` còn người giữ chỉ giảm đếm) | — |
| `PartialEq for DisplayList` | không đệ quy (ngăn xếp); `derive(PartialEq)` của `Primitive`/`ViewportPrimitive`/`ClipGroup` và `SegmentPrimitive::eq` gọi nó đúng một tầng | — |
| `DisplayList::has_text`, `iter_flat` (`FlatIter`) | không đệ quy (ngăn xếp) | — |
| `max_clip_depth`, `ClipGroup::new`, `SegmentPrimitive::new` | không (đọc độ sâu clip lưu sẵn) | — |
| `DisplayList::push` → `Primitive::limit_content` → `DisplayList::limit_depth` | cả ba, chỉ khi kẹp | tham số `budget` (`< MAX_SEGMENT_DEPTH`) |
| `DisplayList::loose_skeleton` | nhóm clip; chép viewport bằng `Clone` | bất biến |
| `damage::loose_eq` | nhóm clip (viewport so bằng `==`, không đệ quy) | bất biến (và `MAX_CLIP_DEPTH`) |
| `DamageTracker::enter`/`leave`/`leaf`/`release_pending` | không (ngăn xếp `stack`/`pending` tự quản) | — |
| `damage::Diff::level` ↔ `Diff::pair` | segment (theo node bản ghi, tức segment bộ vẽ đã duyệt) | bất biến |
| `Gpu::add_list` | nhóm clip, segment; viewport qua `draw_layer` (một lớp, viewport lồng bỏ qua) | bất biến |
| `OffscreenRenderer::render_locked` | `has_text` (không đệ quy) | — |
| Chỉ test: `damage::model::flatten`, `gpu::damage_tests::{Walk::list, fresh_arcs, Reused::add}` | nhóm clip, segment, viewport | bất biến |

Đường xây: chỉ `DisplayList::push` (và `push_rect/text/viewport/clip/segment`, `loose_skeleton` cũng dựng
qua `push`). Test thuộc tính (mục 4) dựng qua mọi đường công khai, kể cả `Primitive` dựng sẵn, sửa
`ViewportPrimitive::content` sau `new`, `Arc` nội dung dùng chung ghép nhiều chỗ, bản chép list con.

- **Vẽ lại khi atlas đầy (sửa Codex e-d1-r3).** Offscreen vẽ CÙNG list lần hai khi atlas glyph đầy giữa
  khung; `FrameWork::add_damage` từng CỘNG `duplicate_segment_keys` của hai lần vẽ nên khoá trùng bị đếm
  gấp đôi. Nay ghi đè bằng số của lần vẽ sau (cùng list), đúng hợp đồng "số khoá trùng trong list của lần
  thử"; doc `FrameStats::duplicate_segment_keys` ghi rõ. Toàn khung/biên giữ quy tắc cũ (toàn khung thắng).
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
| Khoá trùng, dãy khoá giữ nguyên (ở gốc, trong mức con ghi lại, trong nhánh dùng lại) | toàn khung `DuplicateKeys` ở mọi khung còn trùng, đếm 1; hết trùng thì diff thường | `duplicate_keys_force_full_frames_even_when_the_key_sequence_is_unchanged` (kèm đột biến bỏ điều kiện) |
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
| Còn khoá trùng trong một mức (dãy khoá đổi hay không, cả trong nhánh không đổi) | toàn khung `DuplicateKeys` ở MỌI khung còn khoá trùng, đếm `duplicate_segment_keys` (khoá trùng của khung này) | `duplicate_keys_force_a_full_frame_when_keys_change`, `duplicate_keys_force_full_frames_even_when_the_key_sequence_is_unchanged` |
| Nhiều điều kiện cùng lúc | lý do theo thứ tự ưu tiên của `FullReason` | `environment_changes_…` hai hàng "ưu tiên", `renderer_reported_events_…` |
| Atlas đầy giữa khung, offscreen vẽ lại cùng list | toàn khung `Atlas`, `duplicate_segment_keys` bằng số khoá trùng của list (không gấp đôi) | `offscreen_atlas_retry_counts_duplicate_keys_once` (GPU; đỏ trên mã cũ: 4 thay vì 2) |
| Lệnh lồng (segment, nhóm clip, viewport) sâu hơn `MAX_SEGMENT_DEPTH` | kẹp lúc dựng: không còn trong list, không vẽ, không damage; `nested_too_deep` +1 mỗi lần vẽ cho mỗi lệnh ngoài cùng vượt trần trong phần được vẽ | `offscreen_nesting_deeper_than_the_cap_is_clamped_and_counted` (trần, trần + 1, 10 000 tầng; viewport tính chung; chuỗi 200 000 viewport), `offscreen_random_deep_lists_render_within_the_cap`, `offscreen_segment_depth_fits_a_one_mib_stack`, `nesting_depth_is_clamped_when_the_list_is_built` |
| Chữ chỉ ở phần bị kẹp, vẽ không có `TextSystem` | vẽ phần còn lại, không lỗi, `nested_too_deep` +1; chữ ở đúng trần: `Error::Font` | `offscreen_text_check_matches_the_drawn_part` |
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
  `px`, số khoá trùng) bằng nhau ở MỌI khung; mô hình thứ hai không dùng lại nhánh nào. Có 1 251 nhánh
  được dùng lại, trong đó nhánh chứa chữ 408, clip 439, viewport 378 (viewport có viewport lồng 102),
  segment lồng 377; test đòi mỗi loại > 0. (Bản trước ghi 1 255/409/440/379/103/379 là số cũ: chạy lại
  test ở f54e12d, trước vòng sửa e-d1-r2, cũng ra 1 251/408/439/378/102/377; HEAD của vòng này ra đúng
  như vậy.) Trên GPU, `offscreen_damage_covers_changed_pixels` đòi bộ vẽ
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
| Bỏ `DuplicateKeys` | `duplicate_keys_force_full_frames_even_when_the_key_sequence_is_unchanged` (khung có khoá trùng không còn toàn khung) | — (cảnh ngẫu nhiên không sinh khoá trùng) |
| Dùng lại nhánh vô điều kiện (cả khi môi trường đổi hoặc khung trước bỏ primitive) | `branches_recorded_in_a_dropped_frame_…` (biên thiếu lọt sang khung sau: damage chỉ còn biên mới) | hạt 15 bước 5 (xoá): pixel (185, 29) |
| Dùng lại nhánh dù clip đổi | `reusing_a_branch_requires_the_same_clip` (oracle đỏ) | KHÔNG bắt được trong 48 hạt × 30 bước (ca hiếm), nên kiểm bằng bảng tất định |

- **Bất biến độ sâu (sửa Codex e-d1-r4).** `display_list::deep` (chỉ test) sinh list ngẫu nhiên: chuỗi
  `levels` tầng bọc (0, 1, 7, 63, 64, 65, 300, 3 000), mỗi tầng chọn ngẫu nhiên một đường dựng: `push_segment`,
  `push(Primitive::Segment(..))` với `Arc`, `push_viewport`, `ViewportPrimitive::new` rồi sửa trường
  `content` và `push(Primitive::Viewport(..))`, `push_clip`/`push(Primitive::Clip(..))` (độ sâu clip đầy
  thì segment); thêm lá (hình, chữ) và ghép tối đa ba list con dùng chung (mỗi list tới 90 tầng, tự chạm
  trần) bằng `Arc` chung trong segment hoặc bản chép trong viewport. Song song dựng mô hình tham chiếu
  KHÔNG kẹp (kho nút, không đệ quy). Phép kiểm (`Built::check`): độ sâu thật đo lại không đệ quy
  `<= MAX_SEGMENT_DEPTH` và `depth` lưu sẵn đúng quy tắc ở MỌI list con; chữ ký nội dung giữ lại bằng
  chữ ký mô hình sau khi bỏ mọi nút sâu hơn trần tính từ gốc; tổng `too_deep` bằng số nút lồng ở độ sâu
  trần + 1 của mô hình; `has_text` bằng mô hình (chữ trong phần giữ lại). Test:
  `random_lists_of_any_depth_keep_the_depth_invariant` (48 hạt; thêm chép, `==`, `{:?}`, huỷ,
  `loose_skeleton`, `iter_flat`, ba khung damage của bộ vẽ CPU tham chiếu, gồm một khung `fresh_arcs`) và
  `offscreen_random_deep_lists_render_within_the_cap` (GPU, 12 hạt, ba khung mỗi hạt ở mức mặc định:
  `nested_too_deep` tăng đúng số mô hình cho phần được vẽ). Cả hai chạy trên luồng test với stack MẶC
  ĐỊNH (không luồng 64 MiB).
- **Đột biến độ sâu** (hook `cfg(test)` theo luồng `DEPTH_MUTATION` trong `display_list.rs`), mỗi cái làm
  phép kiểm đỏ ở ít nhất một trong 64 hạt × 150 tầng (`depth_mutations_are_caught_by_the_property_check`;
  chỉ dựng và đo không đệ quy, nên list đột biến vẫn huỷ an toàn):

| Đột biến | Bắt bởi |
|---|---|
| `push` không kẹp viewport (`ViewportNotClamped`) | `depth_mutations_…` |
| Viewport đếm riêng, nội dung tính lại từ 0 như r3 (`ViewportCountedApart`) | `depth_mutations_…` |
| `push_segment` thêm thẳng vào list, không qua `push` (`SegmentBypassesPush`) | `depth_mutations_…` |
| Nhóm clip không tăng độ sâu: một tầng đệ quy không được đếm (`ClipNotCounted`) | `depth_mutations_…` |

## 5. Đo

`damage_bench` (`#[ignore]`, hàm bench KHÔNG đổi trong vòng này), home1 (Linux, Xeon E5-2660 v4 2,0 GHz,
L2 256 KB mỗi nhân), `cargo test --release -p macon-engine --lib --locked damage_bench -- --ignored
--nocapture`. Mỗi lần chạy 201 khung đo sau 10 khung khởi động, một luồng. Mỗi segment một hình 8x8 trên
đích 1920x1080, root dựng lại mỗi khung ngoài phần đo. "Phần damage" = (lượt duyệt có ghi + `finish`) −
lượt duyệt không ghi trên cùng list, phân vị của hiệu từng khung; **nóng** (hai lượt đổi thứ tự luân
phiên) và **lạnh** (list vừa chép, lượt có ghi chạy trước), mỗi cách một tracker. Đơn vị ms.

**Cách so từng bước (sửa Codex e-d1-r2).** Mỗi bước là một commit; mỗi commit được build thành một tệp
chạy riêng (md5 khác nhau) trong CÙNG một phiên trên home1, rồi chạy xen kẽ v0, v1, …, v7, v0, … đủ 5 lần
(5 tiến trình) mỗi biến thể, nên mọi biến thể chịu cùng tải máy. Phiên cuối 05:11–05:18 (load average 8,1
lúc đầu, 1,1 lúc cuối). Ô: min–max của 5 lần chạy (trung vị; độ lệch chuẩn σ của 5 lần). (Lần đo đầu của
vòng này dùng chung một thư mục `target` cho mọi biến thể nên cargo coi là một gói và mọi "biến thể" chạy
cùng một tệp; số của lần đó bị bỏ, kịch bản sửa bằng cách chép tệp chạy của từng biến thể ra riêng.)

| Bước | Commit | Thay đổi |
|---|---|---|
| v0 | `f54e12d` | trước vòng này |
| v1 (a) | `f265d13` | bỏ quét phần rời của gốc khi cả hai khung không có lệnh rời ở gốc |
| v2 (b) | `1a55f52` | địa chỉ nội dung và clip vào mục `Child`, `enter` ở gốc không đọc node |
| v3 (c) | `48fa609` | gom node gốc không dùng lại ngay trong lượt so gốc (bỏ một lượt đọc) |
| v4 (d) | `a59b15e` | khoá trùng đúng QĐ-8 (mục 2; sửa đúng hợp đồng, không phải tối ưu) |
| v5 (e) | `7566d6e` | `finish` chỉ so các mục gốc `displaced` |
| v6 (f) | `194ebbe` | `Child` 48 B (clip nén), tem "đã dùng lại" tách khỏi bản ghi cũ, gốc ghi lười |
| v7 (g) | `43b2aac` | đường nhanh ở đầu `enter` cho mục gốc dùng lại tại chỗ |
| v8 (h) | `b53f56b` | bỏ trường đếm trong `DisplayList` của (a); bộ vẽ báo nhóm clip (bản cuối) |

10 000 segment:

| Khung | Bước | p50 nóng | p95 nóng | p50 lạnh | `finish` p50 | byte/segment |
|---|---|---:|---:|---:|---:|---:|
| không đổi | v0 | 0,2414–0,2441 (0,2417; σ 0,0012) | 0,2474–0,3226 (0,2621; σ 0,0268) | 0,2423–0,2447 | 0,0661–0,0668 | 314 |
| không đổi | v1 | 0,2218–0,2286 (0,2221; σ 0,0026) | 0,2283–0,3476 (0,2618; σ 0,0452) | 0,2231–0,2282 | 0,0419–0,0421 | 314 |
| không đổi | v2 | 0,2221–0,2286 (0,2224; σ 0,0025) | 0,2315–0,3357 (0,2710; σ 0,0366) | 0,2232–0,2381 | 0,0838–0,0843 | 393 |
| không đổi | v3 | 0,2051–0,2296 (0,2074; σ 0,0104) | 0,2578–0,3307 (0,2624; σ 0,0326) | 0,2088–0,2350 | 0,0687–0,0720 | 393 |
| không đổi | v4 | 0,2347–0,2370 (0,2356; σ 0,0008) | 0,2427–0,3633 (0,3477; σ 0,0532) | 0,2368–0,2394 | 0,0855–0,0863 | 432 |
| không đổi | v5 | 0,2254–0,2308 (0,2265; σ 0,0019) | 0,2378–0,3488 (0,2841; σ 0,0379) | 0,2278–0,2341 | 0,0002 | 432 |
| không đổi | v6 | 0,1680–0,1819 (0,1782; σ 0,0050) | 0,1902–0,2566 (0,1966; σ 0,0255) | 0,1700–0,1820 | 0,0003 | 288 |
| không đổi | **v7** | **0,0887–0,1140 (0,1136; σ 0,0100)** | 0,1293–0,2170 (0,1919; σ 0,0378) | 0,0907–0,1156 | 0,0003 | 288 |
| đổi 1 | v0 | 0,2436–0,2462 (0,2441; σ 0,0011) | 0,2518–0,3727 (0,2807; σ 0,0495) | 0,2447–0,2485 | 0,0677–0,0684 | 314 |
| đổi 1 | v6 | 0,1873–0,2152 (0,2148; σ 0,0110) | 0,2270–0,3413 (0,3072; σ 0,0482) | 0,1945–0,2188 | 0,0011 | 367 |
| đổi 1 | v7 | 0,1925–0,2298 (0,2281; σ 0,0145) | 0,2010–0,3487 (0,2823; σ 0,0547) | 0,1972–0,2338 | 0,0011 | 367 |
| đổi 10% | v0 | 0,5655–0,5695 (0,5688; σ 0,0014) | 0,5757–0,7111 (0,7021; σ 0,0552) | 0,5637–0,5667 | 0,3334–0,3354 | 314 |
| đổi 10% | v7 | 0,5507–0,5636 (0,5614; σ 0,0047) | 0,5985–0,6856 (0,6390; σ 0,0290) | 0,5512–0,5632 | 0,2713–0,2943 | 367 |

**Bản cuối v8**, phiên riêng 05:22–05:26 (load average 2,4–2,8), xen kẽ v0, v7, v8, 5 lần mỗi biến thể:

| Segment | Khung | v0 p50 nóng | v8 p50 nóng | v0 p95 nóng | v8 p95 nóng | v8 `finish` p50 | byte/segment v0 → v8 |
|---:|---|---:|---:|---:|---:|---:|---:|
| 100 | không đổi | 0,0036–0,0042 | 0,0010–0,0017 | 0,0039–0,0050 | 0,0012–0,0022 | 0,0001–0,0002 | 245 → 225 |
| 100 | đổi 1 | 0,0041–0,0054 | 0,0026–0,0043 | 0,0044–0,0055 | 0,0032–0,0045 | 0,0004–0,0007 | 245 → 286 |
| 100 | đổi 10% | 0,0050–0,0052 | 0,0043–0,0070 | 0,0053–0,0056 | 0,0045–0,0072 | 0,0016–0,0024 | 245 → 286 |
| 1 000 | không đổi | 0,0245–0,0250 | 0,0086–0,0102 | 0,0261–0,0436 | 0,0092–0,0107 | 0,0002 | 196 → 180 |
| 1 000 | đổi 1 | 0,0250–0,0259 | 0,0185–0,0239 | 0,0269–0,0305 | 0,0198–0,0539 | 0,0009–0,0010 | 196 → 229 |
| 1 000 | đổi 10% | 0,0436–0,0488 | 0,0418–0,0439 | 0,0461–0,0844 | 0,0436–0,0671 | 0,0151–0,0170 | 344 → 360 |
| 10 000 | không đổi | 0,2419–0,2559 (0,2466; σ 0,0060) | **0,0950–0,0974 (0,0969; σ 0,0008)** | 0,2951–0,3473 | 0,1029–0,1888 (0,1285; σ 0,0296) | 0,0003 | 314 → 288 |
| 10 000 | đổi 1 | 0,2442–0,2472 | 0,2200–0,2219 | 0,2555–0,3486 | 0,2373–0,3436 | 0,0011–0,0012 | 314 → 367 |
| 10 000 | đổi 10% | 0,5675–0,5833 | 0,5565–0,5621 | 0,5780–0,7226 | 0,5772–0,6966 | 0,2716–0,2729 | 314 → 367 |

- **Mục tiêu 0,2 ms p50 (10 000 segment, khung không đổi, mức `Counters`; con số PM đặt trong brief, không
  nằm trong ADR 0017): ĐẠT.** Bản cuối v8: 0,0950–0,0974 ms p50 (5/5 lần chạy), p95 0,103–0,189 ms; khoảng
  10 ns mỗi segment (v0 cùng phiên 0,242–0,256 ms). v7 ở phiên từng bước: 0,089–0,114 ms p50, p95
  0,129–0,217 ms (một lần chạy có p95 trên 0,2); ở một phiên ồn hơn (load average 4,9–6,9, v0 cùng phiên
  0,241–0,344 ms): 0,113–0,159 ms p50, p95 0,169–0,568 ms.
- **Chi phí ngoài "phần damage" mà bước (a) bản đầu gây ra, đã gỡ ở (h):** cột "chỉ duyệt" (lượt duyệt
  không ghi, như mức `Off`) ở 10 000 segment là 0,937–0,942 ms ở v0 nhưng 0,964–0,99 ms ở v1–v5: trường
  đếm thêm vào `DisplayList` làm mỗi nội dung segment lớn thêm 8 B (cấp phát `Arc<DisplayList>` 40 → 48
  B). Bỏ trường đó (v8): 0,956–0,962 ms (v7 cùng phiên 0,986–0,987). Phần lệch còn lại khoảng 0,02 ms so
  với v0 nằm trong lượt duyệt tham chiếu của bench (mã test, `tracker = None`, không gọi gì của damage;
  mã của nó chỉ đổi ở nhánh `Clip`, bench không có clip), nên nhiều khả năng do sinh mã của tệp test;
  CHƯA chứng minh được và chưa đo được đường `Off` của bộ vẽ GPU thật ở mức này.
- **Vì sao các bước cho kết quả như vậy** (không có profiler trên home1: không có `perf`/`valgrind`,
  `perf_event_paranoid` = 4; kết luận từ các cột): chi phí bị chặn bởi số byte phải chạm mỗi segment. Bằng
  chứng: (b) làm lượt duyệt nhanh hơn nhưng `finish` chậm hơn đúng phần đó vì `Child` lớn lên (24 → 72 B),
  tổng không đổi; (e) đưa `finish` về 0,0002 ms nhưng tổng gần như không đổi (chi phí dời sang `enter`,
  nơi giờ phải tự đọc dòng cache mà `finish` từng đọc); chỉ (f), bớt byte thật sự (mục 48 B, không ghi
  vào bản ghi cũ, gốc không đổi thì không chép), mới giảm tổng (−0,05 ms); (g) bớt lệnh ở đường nóng
  (−0,065 ms). (d) là sửa đúng hợp đồng khoá trùng, tốn +0,03 ms ở bố cục của bước đó (thêm trường và sổ
  sách mỗi mục); (f) và (g) đã trả lại phần đó.
- **Khung có đổi:** "đổi 1" v8 0,220–0,222 ms p50 (v0 cùng phiên 0,244–0,247): segment đổi là segment đầu gốc, nên gốc
  phải chép từ mục đầu và 9 999 mục sau đi đường thường. "đổi 10%" gần như không đổi (v8 0,557–0,562 so với
  0,568–0,583): phần lớn là ghi lại 1 000 nhánh đổi. Hai ca này không có mục tiêu; hướng còn lại nếu cần:
  cho gốc lười chịu được mục thay thế cùng chỉ số (giữ danh sách cũ, vá từng mục) để "đổi 1" gần bằng
  "không đổi".
- Lạnh và nóng lệch < 0,005 ms ở mọi bước.
- **Mức `Off`:** không tính biên nào (mục 2); phần còn lại là `forget()` mỗi khung: 19–32 ns p50 (cột
  "Off: forget", v0 và v7 như nhau), cộng một phép kiểm cờ mỗi lệnh.
- **Bộ nhớ:** O(số segment). Một `Node` 120 B trong kho cộng tem 8 B, một mục `Child` 48 B ở danh sách của
  mức cha (gốc có hai danh sách luân phiên: bản ghi và bản đang dựng; gốc không đổi thì bản đang dựng rỗng);
  số byte/segment ở bảng gồm phần dư dung lượng của các `Vec`. Test: `record_memory_is_linear_in_segments`
  (1 000 và 10 000 segment, byte/segment lệch không quá 2 lần).

**Đo lại sau sửa Codex e-d1-r3.** Vòng này không đổi mã damage, nhưng có đổi các phần liên quan: lượt
duyệt của bench (`Walk`) và bộ vẽ thêm phép kiểm độ sâu segment; `Diff::level` có thêm một điểm đo stack
(`cfg(test)`, có trong bản bench); `DisplayList` có `Drop`/`PartialEq` viết tay. Cùng cách đo như trên:
`510eebe` (đầu vòng, "trước") và HEAD vòng r3 ("sau") build ra hai tệp chạy riêng, chạy xen kẽ 5 lần mỗi
bản, home1, phiên 06:08–06:14 (load average 3,9 lúc kết thúc; số lúc bắt đầu không giữ lại được, lần
chạy hỏng ngay trước đó lúc 06:06 ghi 5,8). 10 000 segment, ms, min–max (trung vị):

| Khung | p50 nóng trước | p50 nóng sau | p95 nóng trước | p95 nóng sau | p50 lạnh sau |
|---|---:|---:|---:|---:|---:|
| không đổi | 0,0870–0,0965 (0,0895) | **0,0765–0,0812 (0,0785)** | 0,101–0,221 | 0,084–0,131 | 0,0726–0,0780 |
| đổi 1 | 0,1845–0,2215 (0,2209) | 0,1990–0,2013 (0,2007) | 0,226–0,347 | 0,208–0,300 | 0,1971–0,1987 |
| đổi 10% | 0,5564–0,5585 (0,5574) | 0,5534–0,5556 (0,5547) | 0,583–0,701 | 0,604–0,700 | 0,5500–0,5514 |

- **Mục tiêu 0,2 ms p50 (10 000 segment, không đổi): vẫn ĐẠT**, 0,077–0,081 ms ở 5/5 lần chạy, p95 tối đa
  0,131 ms. "Sau" nhanh hơn "trước" một chút dù mã damage không đổi: không quy cho sửa đổi nào (nhiều khả
  năng do sinh mã/bố cục của tệp chạy); chỉ kết luận là vòng này không làm chậm phần damage. Cột "chỉ duyệt"
  (lượt duyệt không ghi, nay có phép kiểm độ sâu): trước 0,959–1,094 ms, sau 0,965–1,028 ms (nhiễu lớn hơn
  chênh lệch).

**Stack theo độ sâu segment (sửa Codex e-d1-r3).** Hai cách đo, cùng trên home1 (Linux x86-64, lavapipe):
- Điểm đo `cfg(test)` (`damage::stack_probe`) ghi địa chỉ thấp nhất mà `add_list` và `Diff::level` chạm
  tới, khung thứ hai của chuỗi 1 và 64 tầng (dựng lại `Arc`, đổi lá, nên damage so hết chiều sâu); test
  `offscreen_segment_depth_fits_a_one_mib_stack` in dòng `MEASURED`. Debug: 12 296 B ở độ sâu 1, 189 704 B
  ở độ sâu 64, **2 816 B mỗi tầng**. Release: 5 160 B, 51 528 B, **736 B mỗi tầng**.
- Ngưỡng tràn thật: bản tạm (không commit) nâng trần lên 1 000 000 và vẽ chuỗi độ sâu D (lá có hình và
  chữ, hai khung đổi lá) trên luồng có stack S, tìm nhị phân D; mỗi lần thử là một tiến trình riêng (tràn
  stack thì tiến trình bị huỷ). Độ sâu lớn nhất không tràn: debug 356 (S = 1 MiB), 728 (S = 2 MiB);
  release 1 364 (1 MiB), 2 789 (2 MiB). Khớp số mỗi tầng ở trên (1 MiB / (728 − 356) ≈ 2 818 B).
- Vì vậy trần 64: cảnh xấu nhất trong trần là 64 tầng ở gốc cộng 64 tầng trong một viewport (độ sâu tính
  riêng), khoảng 128 × 2,8 KiB ≈ 360 KiB ở debug, dưới ngưỡng 356 tầng của stack 1 MiB (cỡ luồng chính
  Windows) gần ba lần; release dư khoảng mười lần. Test `offscreen_segment_depth_fits_a_one_mib_stack` vẽ
  đúng cảnh đó (mỗi lớp lồng tiếp tới 10 000 tầng, có chữ ở tầng sâu nhất được vẽ) trên luồng 1 MiB ở bản
  debug: không tràn, `segments_too_deep` = 4 sau hai khung. Chưa đo trên Windows/MSVC (khung có thể khác).

**Đo lại sau sửa Codex e-d1-r4.** Mã damage không đổi; đổi liên quan: `DisplayList` thêm hai trường
(`depth`, `too_deep`; 24 → 40 B), `push` thêm một phép so và một `max`, `Walk`/`add_list` bỏ phép kiểm độ
sâu. Cùng cách đo như trên: `46b1913` (đầu vòng, "trước") và cây r4 ("sau") build thành hai tệp chạy riêng
(md5 khác nhau), chạy xen kẽ trước/sau 5 lần mỗi bản, home1, phiên 07:26–07:27 UTC. Máy BẬN: load average
13,2 lúc bắt đầu, 14,7 lúc kết thúc (r3 đo ở khoảng 4); cột "chỉ duyệt" vì vậy 1,0–2,0 ms (r3: 0,96–1,03).
10 000 segment, "không đổi", ms, min–max (trung vị):

| | p50 nóng | p95 nóng | p50 lạnh |
|---|---:|---:|---:|
| trước (`46b1913`) | 0,0818–0,2498 (0,1108) | 0,141–0,876 | 0,0789–0,1579 |
| sau (r4) | **0,0931–0,1420 (0,1277)** | 0,153–0,755 | 0,0940–0,1318 |

- **Mục tiêu 0,2 ms p50: vẫn ĐẠT** ở 5/5 lần chạy của bản sau (tối đa 0,142 ms). Bản trước có một lần
  0,250 ms trong cùng phiên, nên dao động ở phiên này là do tải máy. Trung vị sau cao hơn trước khoảng
  0,017 ms (4/5 cặp liền nhau sau chậm hơn ở p50 lạnh); với tải này không kết luận được đó là do mã
  (phần damage không đổi; nghi vấn duy nhất là bố cục bộ nhớ của `DisplayList` lớn hơn). Chưa đo lại lúc
  máy rảnh. Một lần chạy riêng bản sau trước đó (07:22, load 15,3–16,5) cho p50 nóng 0,279 / 0,133 /
  0,127 / 0,124 / 0,107 ms (lần đầu vượt 0,2 ms trong lúc tải cao nhất).
- Stack (`offscreen_segment_depth_fits_a_one_mib_stack`, dòng `MEASURED`, home1): debug 12 488 B ở độ sâu
  1, 189 896 B ở độ sâu 64, **2 816 B mỗi tầng**; release 4 904 B, 45 224 B, **640 B mỗi tầng**. Từ r4 độ
  sâu tính chung nên cảnh xấu nhất trong trần là 64 tầng TỔNG (không còn 64 ở gốc cộng 64 trong viewport):
  khoảng 190 KB ở debug trên stack 1 MiB. Test vẽ cảnh đó (gốc và viewport đều kẹp đúng trần, có chữ ở
  tầng sâu nhất được vẽ) trên luồng 1 MiB: không tràn, `nested_too_deep` = 4 sau hai khung.

## 6. Giới hạn

- Biên phần rời của một mức là một hộp bao: đổi một hình rời có thể báo cả vùng bao mọi hình rời của
  mức (bảng: 3 456 px cho một hình 576 px). Ứng dụng muốn damage hẹp thì bọc phần hay đổi vào segment.
- Hình damage chưa gộp, có thể chồng nhau (`damage_rects` lớn hơn cần); `damage_px` đếm hợp nên không
  đếm trùng.
- Ghép theo khoá dùng bảng băm (cấp phát) và dãy con tăng dài nhất O(n log n). Đếm khoá trùng của một mức
  có dãy khoá mới (không tăng ngặt) sắp xếp một bản sao các khoá, O(n log n).
- So `==` nội dung khi `Arc` khác nhau là so sâu: lớp UI nên giữ nguyên `Arc` của nhánh không đổi
  (cũng là điều kiện để nhánh được dùng lại).
- Dùng lại nhánh tìm segment cũ theo vị trí, xét 2 segment kế tiếp: chèn ở giữa hoặc xoá 1 segment vẫn
  dùng lại được phần sau; xoá nhiều segment liền nhau hay đổi thứ tự thì phần sau của mức đó không được
  dùng lại (damage vẫn đúng, chỉ chậm hơn). Sau khung đổi môi trường hoặc khung bỏ primitive, khung kế
  tiếp ghi lại toàn bộ (không dùng lại).
- Đường nhanh (gốc lười, chỉ so mục `displaced`) chỉ có ở MỨC GỐC: mức con được ghi lại thì ghi mọi mục
  như trước. Ở gốc, mục đầu tiên không dùng lại tại chỗ buộc chép phần đầu và các mục sau đi đường thường
  (mục 5, "đổi 1").
- Lệnh lồng sâu hơn `MAX_SEGMENT_DEPTH` (64, segment/nhóm clip/viewport tính chung) bị kẹp lúc dựng
  (đếm ở `nested_too_deep` mỗi lần vẽ). Đây là ĐỔI HÀNH VI so với r3 ở hai chỗ: nhóm clip nay tính một
  tầng, và nội dung viewport không tính lại từ 0; một list hợp lệ ở r3 (vd. 64 segment trong viewport
  trong 64 segment) nay mất phần sâu hơn 64. List chạm trần trả chi phí kẹp mỗi lần `push` ở tầng ngoài
  (đi dọc nhánh sâu nhất, tối đa 64 tầng) và mất dùng lại damage ở nhánh bị chép.
- Oracle mô hình hoá điều kiện môi trường và nội dung list, KHÔNG mô hình hoá việc bỏ primitive vì ngân
  sách hay atlas đầy (hai đường này kiểm ở mức tracker và bằng một test GPU cho `Dropped`).

## 7. Đã chạy / chưa kiểm

- home1 (Linux, lavapipe), sau sửa Codex e-d1-r2 (HEAD của vòng này): `cargo fmt --check && cargo clippy
  --workspace --all-targets --locked -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc --workspace
  --no-deps --locked && MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --skip
  fixed_scene_stats_are_pinned && python3 tools/check_boundaries.py`: xanh (`REMOTE_EXIT=0`); lib 542
  qua, 5 bỏ qua (`#[ignore]`); 37 dòng `test result: ok`, không có `FAILED`, `panicked`, `SKIPPED`
  hay `HANG`; gồm các test `offscreen_*` damage trên lavapipe; ranh giới OK. Cục bộ:
  `python tools/generate_codemap.py --check` khớp. `fixed_scene_stats_are_pinned` vẫn lỗi sẵn trên Linux
  (cả trên `main`) ở `glyph_cache_entries` (9 thay vì 10, font hệ thống). Assert `viewports_skipped` đã
  tách khỏi nó sang test riêng không có chữ `nested_viewport_is_counted_once_per_frame`
  (`tests/resource_snapshot.rs`).
  (Cập nhật: issue #113 đã sửa test này sang font nhúng; gate không còn `--skip`. Xem
  `changes/ISSUE-113.md`.)
- home1, sau sửa Codex e-d1-r3 (HEAD `bba9778`), cùng lệnh gate trên: xanh (`REMOTE_EXIT=0`); lib 549 qua,
  5 bỏ qua (`#[ignore]`); 37 dòng `test result: ok`, không có `FAILED`, `panicked`, `SKIPPED` hay `HANG`;
  ranh giới OK. Cục bộ: `python tools/generate_codemap.py --check` khớp. Test mới của vòng này đã chạy
  riêng trên home1 (lavapipe): `offscreen_atlas_retry_counts_duplicate_keys_once` (và đỏ trên mã cũ:
  4 thay vì 2), `offscreen_segments_deeper_than_the_cap_are_skipped_and_counted`,
  `offscreen_segment_depth_fits_a_one_mib_stack` (debug và release),
  `deep_lists_drop_compare_and_scan_without_recursion`, các test watchdog của `gpu::lock`. Ví dụ
  `runtime_headless` KHÔNG chạy lại ở vòng này (golden trong lượt test workspace vẫn xanh).
- home1, `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- offscreen_`: xanh, gồm
  `offscreen_damage_covers_changed_pixels`, `offscreen_damage_dropped_primitives_force_full_frames`,
  `offscreen_segments_render_like_flat_list`, `offscreen_profile_off_computes_no_damage_geometry`.
- Watchdog: các test GPU damage gọi `render` nhiều lần, và đường đọc ảnh chờ GPU không hạn
  (`wait_indefinitely`). Không đổi hành vi sản phẩm: mỗi test giữ `gpu::test_watchdog()` (chỉ
  `cfg(test)`, quá hạn thì in `HANG: test GPU <tên> …` rồi `abort()`). Sửa Codex e-d1-r3: hạn 300 s
  trước đây tính cho TOÀN test, kể cả lúc `render` chờ khoá GPU dùng chung, nên hàng đợi dài có thể abort
  oan. Nay watchdog theo pha: `lock_gpu` (bản test) báo watchdog của luồng lúc bắt đầu và lúc thôi chờ
  khoá; đồng hồ chạy (300 s) dừng trong lúc chờ, mỗi lần chờ có hạn riêng 300 s; thông báo phân biệt
  "chờ khoá" với "chạy". Sửa Codex e-d1-r5: mỗi thông điệp chuyển pha mang thời điểm đo ở phía gửi
  (luồng test), watchdog tính hạn theo thời điểm đó chứ không theo lúc đọc, nên watchdog chậm (thông điệp
  dồn trong kênh) vẫn tính đúng; pha đã vượt hạn thì báo dù thông điệp kết thúc nó được đọc muộn. Test
  (không cần GPU, không phụ thuộc lịch luồng: thông điệp dựng sẵn với thời điểm trong quá khứ):
  `lock_waits_do_not_count_against_the_run_deadline` (chờ khoá gần bảy lần hạn chạy, không báo),
  `queued_phase_changes_are_timed_by_when_they_were_sent`, `watch_still_flags_overruns_and_stuck_lock_waits`,
  `lock_waits_are_reported_only_to_the_waiting_thread` (thay test r4 dùng hạn 300 ms: kiểm bằng thông điệp,
  mọi lần chờ có hạn 10 s), `lock_gpu_reports_its_wait_to_the_thread_watchdog`; `test_gpu` (giữ khoá suốt
  test) giữ hai hạn như cũ.
- Golden và ví dụ headless không đổi: không có ảnh golden nào được ghi lại; các test golden trong lượt
  test workspace ở trên vẫn xanh; `cargo run -p macon-engine --locked --example runtime_headless --
  --software --check` in `CHECK OK: 62 khung khớp ảnh dựng trực tiếp`.
- home1, sau sửa Codex e-d1-r4 (cây trước khi commit, cùng nội dung các commit r4), cùng lệnh gate trên
  (thêm `set -o pipefail` để mã thoát của `cargo test` không bị `grep` che): xanh (`REMOTE_EXIT=0`); lib
  555 qua, 5 bỏ qua (`#[ignore]`); 37 dòng `test result: ok`, không có `FAILED`, `panicked`, `SKIPPED` hay
  `HANG`; ranh giới OK; `runtime_headless --software --check` in `CHECK OK: 62 khung khớp ảnh dựng trực
  tiếp`. Cục bộ: `python tools/generate_codemap.py --check` khớp, `python tools/check_boundaries.py` OK.
  Lần gate đầu của vòng này ĐỎ ở `tests/viewport_text.rs`
  `text_inside_nested_viewport_without_text_system_is_an_error` (bản đầu cho `has_text` bỏ qua viewport lồng
  viewport); đã bỏ thay đổi đó (mục 2), lần gate thứ hai xanh như trên. Đột biến (in `MUTATION`):
  `ViewportNotClamped` hạt 4 "độ sâu thật 65 vượt trần 64"; `ViewportCountedApart` hạt 0 "depth lưu sẵn 1
  khác quy tắc đếm 6"; `SegmentBypassesPush` hạt 7 "độ sâu thật 66"; `ClipNotCounted` hạt 0 "depth lưu
  sẵn 59 khác quy tắc đếm 60". Tái hiện trước khi sửa (test tạm, không commit, ở `46b1913`): chuỗi 200 000
  viewport, `loose_skeleton()` trên luồng test và `render(.., None)` ở mức mặc định đều "has overflowed its
  stack" (SIGABRT); chữ chỉ ở segment độ sâu 65, `render(.., None)` trả `Error::Font`, `segments_too_deep`
  tăng 0.
- **Chờ chạy:** đường cửa sổ thật (`gpu/surface.rs` gọi cùng `Gpu::draw`, nên `Context::frame_stats()`
  có damage, nhưng chưa chạy trên cửa sổ thật); Windows và GPU phần cứng; atlas đầy trên GPU thật
  (`Atlas` chỉ kiểm ở mức tracker).
- Test GPU damage nằm trong unit test của crate (tên `offscreen_*`) chứ không ở `tests/`, vì thêm test
  tích hợp GPU phải sửa `GPU_TESTS` trong `.github` (WP này không được đổi `.github`). Hệ quả: lượt CI chạy
  `cargo test --workspace` chạy chúng như test thường (thiếu adapter thì in `SKIPPED`).

## 8. Báo PM

- Mục tiêu hiệu năng 10 000 segment không đổi (0,2 ms p50, mức `Counters`, con số của brief) ĐẠT sau vòng
  tối ưu thêm (sửa Codex e-d1-r2): bản cuối 0,095–0,097 ms p50, p95 0,103–0,189 ms (trước vòng này
  0,242–0,256 ms cùng phiên). Số từng bước, cách đo và những bước không có lợi ở mục 5. Mục tiêu không bị
  nới. Khung có đổi không có mục tiêu: "đổi 1" 0,220–0,222 ms, "đổi 10%" 0,557–0,562 ms.
- Khoá trùng nay đúng hợp đồng QĐ-8 ở mọi khung (mục 2); `duplicate_segment_keys` đổi nghĩa (số khoá
  trùng của list lần này, không chỉ khi phải ghép theo khoá).
- Thêm điều kiện toàn khung `Dropped` ngoài bảng ADR (mục 2).
- Vòng sửa Codex e-d1-r3: (1) `duplicate_segment_keys` không còn gấp đôi khi offscreen vẽ lại vì atlas
  đầy; (2) trần `MAX_SEGMENT_DEPTH` = 64 theo quyết định PM, phần sâu hơn không vẽ và đếm ở
  `Diagnostics::segments_too_deep`, huỷ/so list an toàn ở mọi độ sâu, bỏ luồng 64 MiB trong test; số đo
  stack và ngưỡng tràn thật ở mục 5; ngân sách damage đo lại 0,077–0,081 ms p50 (vẫn đạt); (3) watchdog
  test không tính thời gian chờ khoá GPU vào hạn chạy; (4) rustdoc khoá trùng đồng bộ với hợp đồng.
- Vòng sửa Codex e-d1-r4: (1, chặn) thiết kế lại trần độ sâu thành bất biến lúc dựng: segment, nhóm clip
  và viewport tính chung một độ sâu, `DisplayList::push` kẹp, mọi phép duyệt đệ quy (kể cả `derive(Clone)`,
  `derive(Debug)`) bị chặn theo cấu trúc; bảng kiểm kê ở mục 2, test thuộc tính và đột biến ở mục 4.
  `Diagnostics::segments_too_deep` đổi tên `nested_too_deep`, thêm `DisplayList::depth()`. Đổi hành vi so
  với r3 (mục 6): nhóm clip tính một tầng, viewport không tính lại từ 0. (2) watchdog của test 1 MiB tạo
  trong luồng vẽ; test mới chứng minh watchdog ở luồng cha báo oan và watchdog ở luồng chờ khoá thì không.
  (3) chữ sâu hơn trần không còn gây `Error::Font`. CẦN PM QUYẾT: chữ chỉ trong viewport lồng viewport
  (bộ vẽ không vẽ) vẫn đòi `TextSystem` theo hợp đồng có từ trước (`tests/viewport_text.rs`); muốn đồng
  nhất hẳn với bộ vẽ thì phải đổi hợp đồng đó. Ngân sách damage đo lại khi máy bận: 0,093–0,142 ms p50
  (vẫn đạt, mục 5).
- Vòng sửa Codex e-d1-r5 (chỉ hạ tầng test, không đổi mã sản phẩm): (1) watchdog tính hạn theo thời điểm
  chuyển pha do luồng test ghi; (2) test luồng chờ khoá không còn phụ thuộc thời gian thực, mọi lần chờ có
  hạn; (3) sửa mô tả test `iter_flat` (mục 1). Chi tiết ở mục 7.
- Biên phần rời theo hộp bao mỗi mức (mục 6): E-D2 có thể tách theo lệnh nếu số đo cho thấy cần.
- Mục "Quyết định của PM về ngân sách" của vòng trước (đề xuất chấp nhận 0,25 ms, chờ chủ dự án) không
  còn cần: số đo mới đạt mục tiêu ban đầu, nên đã bỏ mục đó.
