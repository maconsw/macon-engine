# REVIEW-CORE: ba lỗi lõi tìm ra khi soát `aef04b39`

Đường dẫn mã tính từ `crates/macon-engine/src/`. Mỗi mục có test đỏ trước khi sửa. **Không có số đo nào ở tài liệu này**: phần đo
còn nợ ở cuối.

## 1. Hẹn giờ đã huỷ vẫn được phát ở cửa sổ

- **Lỗi:** vòng lặp cửa sổ gỡ mọi hẹn đến hạn khỏi bảng rồi mới phát, nên `cancel_timer` không chặn được hẹn cùng loạt. Headless gỡ
  từng hẹn nên không lỗi.
- **Sửa:** `runtime::loop_state::fire_due`. Hẹn đến hạn rời hàng đợi cả loạt nhưng chỉ rời bảng khi tới lượt bắn; hẹn đặt trong lúc phát
  thuộc lượt sau, nên hẹn 0 ms không tạo vòng lặp vô hạn. Hẹn khung cũng huỷ được như hẹn báo.
- **Test:** `cancelling_a_timer_due_in_the_same_turn_stops_it` (đỏ trước), `a_timer_set_while_timers_fire_waits_for_the_next_turn`,
  `a_due_timer_can_be_cancelled_until_it_fires`.

## 2. Glyph lớn hơn atlas bị coi là atlas đầy

- **Lỗi:** một glyph quá 2048 px (màu: 1024 px) làm offscreen trả lỗi cho cả ảnh, và cửa sổ xoá atlas, nạp lại mọi glyph ở mỗi khung.
- **Sửa:** glyph quá cỡ đi cùng đường với glyph không vẽ được: để trống, nhớ khoá, đếm `glyphs_unsupported`. Glyph COLR v1 quá 1024 px đã
  theo quy tắc này từ trước. Bộ đếm này không góp vào `Gpu::drop_mark`, đúng vì kết quả chỉ phụ thuộc nội dung và scale.
- **Hành vi đổi:** `OffscreenRenderer::render` trả `Ok` thiếu một glyph, trước đây là `Error::Device`.
- **Test:** `a_glyph_larger_than_the_atlas_does_not_reset_it_every_frame`, `atlas_limits` (cả hai đỏ trước). Hai test dùng
  `check_systems_sharing_a_renderer` từng dùng glyph quá cỡ để ép xoá atlas: giờ làm đầy atlas bằng 300 emoji.
- **Còn lại:** chưa vẽ glyph đó ở cỡ nhỏ rồi phóng lên.

## 3. Hình và chữ ngoài vùng nhìn không bị bỏ sớm

- **Lỗi:** hình đặc, hình gradient và glyph nằm ngoài clip vẫn ghi instance, vẫn dùng ngân sách và trần stop của khung, nên có thể làm phần
  nhìn thấy bị bỏ hoặc đổi sang màu lùi.
- **Sửa:** `damage::quad_misses` so quad (kể cả dải khử răng cưa, nới thêm 1 px) với clip ở toạ độ khung, trước khi xin chỗ và mã hoá
  gradient. Điều kiện là tập con của `quad_box(..) == None`, nên biên damage và mực của lớp giữ nguyên. So với clip của khung chứ không với
  target của lớp: lá ngoài target vẫn phải báo mực để lớp dựng lại đủ rộng.
- **Chữ:** glyph ngoài clip vẫn góp vào biên của lệnh chữ, chỉ không ghi quad. Glyph đã có trong atlas bị bỏ trước khi xin chỗ.
- **Test:** `offscreen/cull_tests.rs`; bốn test đầu đỏ trước, `culling_does_not_change_a_pixel_at_the_edges` giữ mép ảnh.
- **Test cũ phải sửa:** tám test dựng cảnh có nội dung ngoài vùng nhìn.
  - Bốn test ngân sách (`idle_viewports_yield_before_anything_is_dropped`, `idle_msaa_never_cuts_a_long_text`,
    `layer_replay_glyph_cache_budget_differs`, `retained_dropped_primitives_shed_the_target_first`) dùng nội dung đó để lấp đầy ngân sách:
    chuyển nội dung vào trong khung, giữ nguyên điều được kiểm. `layer_replay_glyph_cache_random_model` dùng chung cảnh nên cũng đổi.
  - Hai test `budget_total` của `tests/text_color.rs` ước lượng tổng byte bằng cách coi mọi chữ không bị đếm là bỏ đều có ghi instance:
    thu nhỏ chữ và nới đích để mọi chữ nằm trong khung.
  - Hai test đếm byte đổi số mong đợi: `a_2d_frame_costs_what_it_cost_before_3d` bớt 448 byte (7 hình × 64) ở hai cảnh có viewport;
    `counters_add_one_buffer_and_ninety_six_bytes_per_shadow` bớt 64 byte của hình nằm ngoài khung.

### Còn lại

- Chữ ngoài vùng nhìn **vẫn được dàn, rasterize và chiếm atlas cùng cache 4096 glyph**: cỡ ảnh thật của glyph chỉ biết sau khi rasterize. Bỏ
  sớm hơn cần một biên an toàn theo font.
- Phép cắt chuỗi theo ngân sách (`budget_cut`) chạy trước khi dàn, nên một chuỗi rất dài vẫn có thể bị cắt vì phần không nhìn thấy.
- Danh sách rất dài vẫn tốn CPU theo số lệnh. Ứng dụng vẫn nên tự bỏ dòng ngoài vùng nhìn.

### Phép đo còn nợ (chưa chạy)

Mục 3 thêm việc vào đường nóng: mỗi hình tính quad thêm một lần và tối đa bốn phép so; mỗi glyph thêm bốn phép so. Chưa biết trình biên dịch có
gộp phần tính trùng không. Trước khi coi là không chậm đi, cần:

1. N-1 và N-2 của `changes/WP-LAYER.md` (A = cha của commit mục 3, B = commit mục 3), cảnh mọi hình đều nhìn thấy: `direct` và `s0`, encode
   và render.
2. Số lệnh mỗi hình của `add_rect_leaf` và mỗi glyph của `queue_text`, cùng cặp A/B.
3. Lợi ích: danh sách 10.000 dòng (nền và chữ) chỉ thấy 30 dòng, đo `encode_ns`, `upload_ns`, `instance_bytes`.
4. Chạy lại kit đột biến của WP-LAYER. Phép tra cache glyph chuyển từ `slot` sang `queue_text`, nên M43 được viết lại cùng ý nghĩa ở chỗ
   mới. Mới kiểm rằng mỏ neo của mọi đột biến khớp, chưa chạy đột biến nào.
