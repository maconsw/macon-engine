# ENG-MAP: nhóm tứ giác giữ trên GPU và camera 2D

Issue #459, mục E2 và E3. Thiết kế và API: ADR 0023. API là Experimental.

## 1. Kết quả trên home1 (card phần mềm)

Đo ngày 2026-12-25, llvmpipe (LLVM 20.1.2), 1920 × 1080, 15 khung mỗi dòng, lấy trung vị, camera dịch mỗi khung, cổng đo độc quyền:

```sh
cargo run -p macon-engine --release --locked --example quad_bench -- --software --frames 15
```

| Số hình | Cách vẽ | CPU mỗi khung (ms) | Pass vẽ trên llvmpipe (ms) | Byte ghi mỗi khung |
|---|---|---|---|---|
| 1.000 | `RectPrimitive` | 0,591 | 30,3 | 64.000 |
| 1.000 | nhóm | 0,125 | 32,2 | 256 |
| 10.000 | `RectPrimitive` | 6,302 | 57,4 | 640.000 |
| 10.000 | nhóm | 0,131 | 52,4 | 256 |
| 100.000 | `RectPrimitive` | 79,367 | 328,7 | 6.400.000 |
| 100.000 | nhóm | 0,123 | 329,8 | 256 |
| 100.000 | nhóm, đổi 10 màu mỗi khung | 0,148 | 295,1 | 256 + 40 |
| 100.000 | nhóm xoay 0,3 rad | 0,127 | 327,2 | 256 |

- CPU mỗi khung = dựng danh sách + encode + upload. Với nhóm, số này không tăng theo số hình.
- 40 byte màu ghi qua `set_quad_colors`, không nằm trong cột `frame_bytes` mà ví dụ in ra; test
  `camera_moves_upload_the_same_bytes_for_any_group_size` kiểm phần này.
- Cột "Pass vẽ" đo trên `df574ab2`, trước khi `quads.wgsl` đổi sang tính diện tích chính xác (ADR 0023 QĐ-4) và nới hình rộng hơn.
  Hai cột còn lại không phụ thuộc shader.
- So shader cũ và mới trên home1 (llvmpipe, `--frames 8`, xen kẽ cũ/mới hai lượt, cổng KHÔNG độc quyền nên nhiễu), pass vẽ, ms:
  nhóm 100.000: cũ 145 và 189, mới 226 và 197; nhóm xoay 100.000: cũ 182 và 131, mới 219 và 232. Shader mới chậm hơn khoảng 25–45 % ở
  mức này trên card phần mềm; trên card thật chưa đo.
- Thời gian pass vẽ là do CPU giả làm card. Nó **không** cho biết tốc độ trên card thật. Hai cách vẽ ngang nhau trong nhiễu của máy chỉ
  đúng với shader cũ (`df574ab2`, bảng trên); với shader diện tích chính xác thì nhóm chậm hơn, xem gạch trên.
- Sau hai phép đo đó, phần nới ở 1 mẫu hẹp lại (`margin_reaches` của `quads.wgsl`). Số fragment của cảnh 100.000 hình, đếm trên GPU phần
  mềm bằng test `the_single_sample_margin_draws_fewer_fragments`: không xoay 2.468.469 còn 1.577.304 (giảm 36 %), xoay 0,3 rad
  2.990.227 còn 1.779.609 (giảm 40 %). Ảnh giống từng byte (`the_single_sample_margin_changes_no_byte`). 4 mẫu không đổi. Chưa đo lại
  thời gian.

## 2. Đo trên RTX (chưa chạy)

Trên máy có card, từ gốc repo, lúc không có việc GPU nào khác:

```sh
cargo run -p macon-engine --release --locked --example quad_bench -- --frames 120
```

Dòng đầu phải ghi đúng tên card và `gpu timing: true`. Cần xem ở dòng `quads 100000` và `quads rotated 100000`: `cpu_ms + gpu_ms` dưới 16,6 ms
thì đạt 60 khung/giây ở phần engine. Chạy ba lần, ghi cả ba.

Xem bằng mắt trên cửa sổ (cần màn hình):

```sh
cargo run -p macon-engine --release --locked --example map_quads
```

Kéo để dịch, lăn chuột để phóng quanh con trỏ, nhấn phải để xoay, nhấn trái một lô thì lô đó thành vàng. Hình không giật và không rung khi phóng lớn.

## 3. Chạy trên trình duyệt (chưa chạy)

Công cụ và cách phục vụ trang như `changes/WP-WEB.md` mục 4:

```sh
cargo build -p macon-engine --example map_quads --target wasm32-unknown-unknown --release --locked
wasm-bindgen --target web --no-typescript --out-dir target/map_quads target/wasm32-unknown-unknown/release/examples/map_quads.wasm
cp crates/macon-engine/examples/map_quads/index.html target/map_quads/
python -m http.server 8080 --bind 127.0.0.1 --directory target/map_quads
```

Mở `http://localhost:8080/` bằng cửa sổ Chrome thường, thử các thao tác ở mục 2, console không được có lỗi.

## 4. Gộp với nhánh API 3D (PR #458)

**Đã làm 2026-12-26:** bốn bước dưới đây, kèm một chỗ mục này chưa ghi (`PostMultipliedOutput::refusal`); xem `changes/WP-3D.md` mục 21.

Nhánh đó có bước lấy lại byte riêng cho lưới và texture (`Gpu::reclaim_from`). Nhánh này có bản cho nhiều kho ở `gpu/reclaim.rs`; hai hàm
`wait_gpu` và `helped_by_gpu_room` của `textures.rs` chép nguyên văn từ đó nên git gộp sạch. Khi gộp:

1. Thêm `Meshes` vào `Store`, `Store::ALL` và ba hàm `pending_in`, `poll_stores`, `wait_for_stores`.
2. `create_texture`, `create_texture_blocking`, `reclaim_textures`: lấy bản của nhánh này, bỏ `reclaim_meshes_for`.
3. `create_mesh` gọi `reclaim_for(Store::Meshes, demand.gpu)` thay `reclaim_from(Store::Textures, ..)`; bỏ `reclaim_from` và `Store` ở
   `meshes.rs`.
4. Giữ test của cả hai nhánh (`meshes/window_tests.rs`, `reclaim/tests.rs`). Bộ canh chờ GPU ở `frame_timer.rs`: lấy bản của nhánh này,
   rồi thêm phần `meshes.rs` của nhánh kia.

## 5. Đề xuất: bỏ phần ngoài khung nhìn (chưa làm)

Hiện mỗi lệnh vẽ gửi cả nhóm: 100.000 hình là 600.000 đỉnh, kể cả khi chỉ thấy một góc bản đồ. Hình ngoài màn không tốn fragment.

- **Cách làm:** chia nhóm thành các ô, mỗi ô là 1.024 hình **liền nhau trong mảng**, giữ hộp bao của mỗi ô trên CPU. Lúc vẽ, bỏ ô có hộp
  bao (nới 1 px, xoay theo camera) nằm ngoài vùng cắt, gộp các ô còn lại liền nhau thành một lệnh vẽ. Không đổi API, buffer hay thứ tự đè.
- **Chi phí, ước lượng:** 98 hộp cho 100.000 hình, dưới 4 KB CPU, dưới 10 µs mỗi lệnh vẽ. `update_quads` nới hộp của ô bị đổi.
- **Lợi, ước lượng theo số học** (lưới 316 × 316 lô, khung nhìn thấy 1/3 mỗi chiều, tức 11 % số lô): ứng dụng xếp lô theo hàng thì còn vẽ
  khoảng 35 % số hình; xếp theo khối 32 × 32 lô thì khoảng 20 %, tức 600.000 đỉnh còn khoảng 120.000. Thấy cả bản đồ thì không lợi gì.
- **Không chọn lúc đầu:** engine tự sắp lại theo lưới không gian. Nó đổi thứ tự đè của hình chồng nhau, và biến `set_quad_colors` một đoạn
  liền thành nhiều lần ghi rời.
- **Khi nào làm:** sau khi đo mục 2 trên card thật. Nếu `quads 100000` đã xa dưới 16,6 ms thì chưa cần.

## 6. Chưa kiểm

- Tốc độ trên card thật; cửa sổ thật; trình duyệt (mới `cargo check` cho `wasm32`).
- Android, iOS, DirectX 12, Metal.

## 7. Khe giữa các hình chung cạnh (ADR 0023 mục 6)

Mô hình CPU (cần numpy, khoảng 15 giây), màu tuyến tính 0–1, đục đen trên nền trắng:

```sh
python changes/ENG-MAP-seam/model.py --check
```

| Cách | Khe | Mép ngoài (px) | Lô rời 0,3 px | Lưới 0,3 px kín | Nhiều màu, kín (lệch / đổi khi dịch) | Nhiều màu, hở (lệch / đổi khi dịch) | Alpha 0,5 | Đè sai |
|---|---|---|---|---|---|---|---|---|
| nay | 0,316 | 0,00 | 1,0–1,0 × | 0,355 | 0,233 / 0,034 | 0,105 / 0,028 | 0,062 | 0,000 |
| a: trần, 4 mẫu | 0,000 | 0,01 | 0,0–5,6 × | 0,000 | 0,121 / 0,178 | 0,148 / 0,214 | 0,062 | 0,000 |
| a: trần, 1 mẫu | 0,000 | 0,00 | 0,0–11,1 × | 0,000 | 0,259 / 0,387 | 0,376 / 0,593 | 0,250 | 0,000 |
| b: cộng, float16 | 0,000 | 0,00 | 1,0–1,0 × | 0,000 | 0,000 / 0,047 | 0,000 / 0,038 | 0,000 | 0,350 |
| b: bão hoà, 8 bit | 0,004 | 0,00 | 1,0–1,0 × | 0,008 | 0,005 / 0,047 | 0,013 / 0,036 | 0,002 | 0,000 |
| c: nới 0,5 px | 0,002 | 0,50 | 18,8–18,8 × | 0,000 | 0,097 / 0,072 | 0,257 / 0,070 | 0,243 | 0,000 |
| c': tâm thì 1 | 0,000 | 0,16 | 1,0–11,1 × | 0,000 | 0,172 / 0,244 | 0,304 / 0,280 | 0,250 | 0,000 |
| c'': tâm thì 1, dốc đôi | 0,000 | 0,25 | 2,0–11,1 × | 0,000 | 0,122 / 0,165 | 0,277 / 0,206 | 0,250 | 0,000 |
| c*: dải 0,5 px | 0,000 | 0,31 | 7,6–11,1 × | 0,000 | 0,114 / 0,119 | 0,262 / 0,128 | 0,062 | 0,000 |
| c*: dải 1 px | 0,000 | 0,56 | 22,3–22,7 × | 0,000 | 0,102 / 0,075 | 0,256 / 0,074 | 0,062 | 0,000 |
| c*: dải theo cỡ | 0,000 | 0,31 | 22,3–22,7 × | 0,000 | 0,102 / 0,075 | 0,256 / 0,074 | 0,062 | 0,000 |
| d: lót bản nới | 0,000 | 0,52 | 18,8–19,4 × | 0,000 | 0,038 / 0,037 | 0,243 / 0,037 | 0,355 | 0,000 |

- **Khe:** nền lộ nhiều nhất trong lòng 6 lô chung cạnh và lưới 4 × 4 lô có góc chung, 4 góc xoay × 3 vị trí. **Lưới kín:** cùng phép đo
  ở lưới lô 0,3 px.
- **Mép ngoài:** mỗi cạnh của hình 12 px to thêm bao nhiêu. **Lô rời:** tổng độ phủ chia cho diện tích thật, nhỏ nhất và lớn nhất khi
  dịch; hai số khác nhau là nhấp nháy.
- **Nhiều màu:** lưới bước 0,3 px, xoay 0,13 rad, lô 0,3 px (kín) hay 0,24 px (hở). "Lệch": RMS so với trung bình màu theo diện tích;
  "đổi": RMS giữa hai ảnh khi dịch 0,21 px mỗi trục. Ảnh lý tưởng tự đổi 0,047 (kín) và 0,038 (hở).
- **Alpha 0,5:** lệch lớn nhất khỏi 0,5 ở 6 lô chung cạnh. **Đè sai:** màu hình dưới lọt qua hình trên.
- `c*: dải theo cỡ` là cách đã chọn (`QuadGroupPrimitive::seamless`).
- **Chấm ở mép ngoài** (ngoài bảng; `Scene.draw`, 6 lô 5 × 12 px so với một hình liền 30 × 12 px, 5 góc × 12 vị trí): đầu mỗi cạnh chung
  đậm hơn hình liền tới 0,25 khi bật, nhạt hơn tới 0,25 khi tắt.

Nền lộ nhiều nhất, đo trên llvmpipe qua `OffscreenRenderer` (test `survey_of_seamless_ways`; nền trắng, 12 cảnh mỗi cột). Cách (a) vẽ bằng
path ở `Msaa::X4`; (c), (d) vẽ bằng hình đã nới sẵn; (b) chỉ có số của mô hình vì cần pipeline riêng.

| Cách | 6 lô | Có góc chung | Lưới 0,3 px |
|---|---|---|---|
| nay, 1 hay 4 mẫu | 0,250 | 0,314 | 0,360 |
| a: trần, 4 mẫu | 0,000 | 0,000 | chưa đo |
| c: nới 0,5 px | 0,003 | 0,003 | 0,000 |
| d: lót bản nới | 0,001 | 0,001 | 0,000 |
| **`seamless`** | **0,000** | **0,000** | **0,000** |

Chi phí của `seamless`:

- Pass, lượt vẽ, buffer: không thêm. Byte mỗi khung: vẫn 256. Bộ nhớ GPU: không thêm.
- Fragment của cảnh 100.000 hình ở mục 1 (1 mẫu, test `the_single_sample_margin_draws_fewer_fragments`): không xoay 1.577.304 thành
  1.671.611 (thêm 6 %), xoay 0,3 rad 1.779.609 thành 1.675.096 (bớt 6 %). Mỗi fragment ở mép tính ít hơn vì không cắt đa giác.
- (b), để so, ở canvas 1.148 × 566: đích riêng 2,6 MB (8 bit) hay 5,2 MB (`float16`), thêm một pass và 649.768 fragment ghép.
- Chưa đo thời gian. Chưa xem trên card thật và trình duyệt.
- `quad_tests/seamless.rs` đòi đúng từng byte màu lô. Màu test khi giải mã rồi trộn lại vẫn là đúng một mã 8 bit, nên chỉ lệch khi card làm
  tròn sai quá nửa mã; llvmpipe sai tối đa 0,4 mã (`changes/WP-PATH.md`, `ε_q`). Card thật chưa đo, nên chưa thêm dung sai. Nếu test đỏ
  ở đó, đo `ε_q` của card trước khi nới.

## 8. Cỡ nhỏ nhất và viền (issue #481, ADR 0023 mục 7)

- **Kiểm bằng gì:** `quad_tests/look.rs` so ảnh llvmpipe với mô hình CPU `f64` viết riêng (`reference_with`), lệch không quá 2/255: 1 và 4 mẫu,
  camera xoay, ba tỷ lệ màn hình, riêng từng tuỳ chọn và gộp cả với `seamless`. `margin_tests.rs` thử cả hai tuỳ chọn với phần nới hẹp.
- **Khi tắt:** một test tạm (không giữ trong repo) vẽ 960 cảnh ngẫu nhiên, 40 hình mỗi cảnh, bằng `quads.wgsl` của `0c60ce3c` và bản mới, ở
  đích 1 mẫu, sRGB và thường, `seamless` tắt và bật: giống từng byte. Byte mỗi khung vẫn 256, cùng số lượt và buffer.
  Test thường trực là `quads_without_options_match_rects_byte_for_byte`: hình không xoay giống từng byte cùng cảnh vẽ bằng `Primitive::Rect`, vốn
  không dùng `quads.wgsl`. Hình xoay khi tắt do `quad_pixels_match_the_cpu_reference` giữ, với dung sai 2/255.
- **Đột biến:** 12 bản sửa sai một chỗ, chạy mọi test có tên chứa `quad` trên llvmpipe. Lần đầu 10 bản bị bắt; số 8 và 10 sống, nên thêm test
  `seamless_follows_the_drawn_size_and_its_own_coverage`, sau đó cả hai bị bắt.

| # | Sửa sai | Bị bắt bởi (`look::` nếu không ghi khác) |
|---|---|---|
| 1 | cỡ nhỏ nhất không chia đôi | `a_minimum_size_matches_the_cpu_reference` và ba test khác |
| 2 | cỡ nhỏ nhất bỏ tỷ lệ màn hình | `a_minimum_size_matches_the_cpu_reference` |
| 3 | bề rộng viền bỏ tỷ lệ màn hình | `an_outline_matches_the_cpu_reference` |
| 4 | bỏ kiểm số âm | `bad_options_skip_the_group` |
| 5 | nới cả hình cỡ 0 | `options_without_effect_change_no_byte` |
| 6 | màu viền không nhân alpha của hình | `an_outline_matches_the_cpu_reference` |
| 7 | bỏ alpha của viền | `an_outline_matches_the_cpu_reference` |
| 8 | phần ruột không bị chặn bởi độ phủ của hình | `seamless_follows_the_drawn_size_and_its_own_coverage` |
| 9 | bỏ kiểm ruột rỗng | `an_outline_matches_the_cpu_reference` |
| 10 | dải mờ tính theo cỡ chưa nới | `seamless_follows_the_drawn_size_and_its_own_coverage` |
| 11 | hình vẽ ra tính theo cỡ chưa nới | `margin_tests` và ba test khác |
| 12 | viền chỉ rộng một nửa | `an_outline_matches_the_cpu_reference` |
- **Chưa kiểm:** card thật, trình duyệt.

### Nợ: đo thời gian

Khi tắt, mỗi fragment thêm vài phép so; mỗi hình thêm một varying `vec4`. Khi bật viền, pixel ở dải viền tính diện tích hai lần. Chưa đo.
Lúc máy có card rảnh, chạy xen kẽ ba lượt trên bản trước (`0c60ce3c`) và bản này, so cột GPU của `quads 100000` và `quads rotated 100000`:

```sh
cargo run -p macon-engine --release --locked --example quad_bench -- --frames 120
```

Lệnh này chỉ đo lúc **tắt**. `quad_bench` chưa có cờ bật viền hay cỡ nhỏ nhất; muốn đo lúc bật thì thêm `.with_outline(1.0, ..)` vào lệnh
`push_quads` của ví dụ trong bản đo.

## 9. `Proxy::wake` không mang dữ liệu: hàng đợi của ứng dụng là đủ

Chỉ phân tích, không có mã (issue #481).

- **Đủ, nếu theo đúng thứ tự:** cho dữ liệu vào hàng đợi rồi mới `wake()`; khi nhận `Woken` thì lấy **hết** hàng đợi. Nhiều `wake` gộp thành
  một `Woken`, nên lấy từng món một sẽ bỏ sót; lấy hết thì không mất món nào.
- **Trên web:** trang và vòng lặp cùng một luồng, nên hàng đợi là `Rc<RefCell<VecDeque<T>>>`, như `web_map`. Trên native là `mpsc::channel`, như
  mẫu ở rustdoc của `Proxy::wake`.
- **Khi ứng dụng đã dừng:** `wake()` trả lỗi, phía gửi biết để bỏ dữ liệu.
- **Nếu engine mang dữ liệu:** `App` và `Proxy` phải có thêm kiểu sự kiện của ứng dụng (vỡ API), hoặc dùng `Box<dyn Any>` (mất kiểm kiểu lúc biên
  dịch). Engine cũng phải giữ hàng đợi không trần thay cho ứng dụng, trong khi ứng dụng mới biết dữ liệu cũ có bỏ được không.
- **Nếu vẫn muốn bớt mã lặp:** thêm một cặp trong `scheduler`, không đụng `App`: `Proxy::channel::<T>() -> (WakeSender<T>, Receiver<T>)`, trong đó
  `WakeSender::send` là gửi rồi `wake`. Nó chỉ tiết kiệm vài dòng.
- **Đề nghị:** không thêm. Giữ quyết định 2026-12-25 của ADR 0018 (E5).

## 10. Chọn cạnh có viền (issue #486, ADR 0023 mục 8)

- **Kiểm bằng gì:** `quad_tests/edges.rs` so ảnh llvmpipe với mô hình CPU `f64` (`Placed::covers`), lệch không quá 2/255: đủ 16 tổ hợp cạnh, bốn
  bề rộng viền, 1 và 4 mẫu, camera xoay, ba tỷ lệ màn hình, có và không `seamless`, có `min_size`. Nhà 3 × 2 lô so với một hình liền: mọi pixel có
  tâm trong nhà lệch không quá 2/255, ở bốn góc xoay.
- **Đỏ trước:** với `set_quad_edges` rỗng, 9 test của `quad_tests` hỏng, 28 test qua.
- **Khi không dùng:** `quads.wgsl` chỉ tách hai hàm (`placed`, `seam_cover`). Một test tạm (không giữ trong repo) vẽ 600 cảnh ngẫu nhiên, 40 hình mỗi
  cảnh, bằng `quads.wgsl` của `cbff781d` và bản mới, 1 mẫu, sRGB và thường, `seamless` tắt và bật: giống từng byte. Byte nhóm, byte khung, số lượt
  và số buffer giữ nguyên (`edges_cost_memory_only_when_used`).
- **Đột biến:** 16 bản sửa sai một chỗ. Lần đầu 15 bản bị bắt; số 4 sống, nên thêm `one_wide_edge_covers_the_whole_seamless_quad`, sau đó nó bị bắt.

| # | Sửa sai | Bị bắt bởi (`edges::` nếu không ghi khác; một test tiêu biểu) |
|---|---|---|
| 1 | `TOP` thành `BOTTOM` | `each_name_is_its_own_side` |
| 2 | `seamless`: ruột không kéo dài qua cạnh không viền | `a_building_of_many_lots_looks_like_one_shape` |
| 3 | tâm ruột lệch ngược phía | `each_name_is_its_own_side` |
| 4 | bỏ kiểm viền phủ hết hình | `one_wide_edge_covers_the_whole_seamless_quad` |
| 5 | ruột không nhân dải mờ của cạnh không viền | `chosen_edges_match_the_cpu_reference` |
| 6 | `seamless`: dùng công thức của mục 7 | `a_building_of_many_lots_looks_like_one_shape` |
| 7 | nhầm phía gần nhất | `chosen_edges_match_the_cpu_reference` |
| 8 | trả màu ruột sớm ở pixel chạm mép hình | `chosen_edges_match_the_cpu_reference` |
| 9 | tâm ruột không xoay theo hình | `chosen_edges_match_the_cpu_reference` |
| 10 | phía trái đọc bit phải | `each_name_is_its_own_side` |
| 11 | dùng pipeline riêng cả khi không có viền | `edges_cost_memory_only_when_used` |
| 12 | huỷ nhóm không trả byte của buffer cạnh | `edges_cost_memory_only_when_used` |
| 13 | tạo buffer cả khi đủ bốn cạnh | `edges_cost_memory_only_when_used` |
| 14 | bỏ qua `first` khi ghi | `edges_stay_until_they_are_set_again` |
| 15 | không lấy lại byte chờ của kho khác | `reclaim::tests::chosen_edges_take_the_bytes_of_a_destroyed_texture` |
| 16 | clip bo góc dùng pipeline thường | `edged_groups_mix_with_clips_and_plain_groups` |

- **Chưa kiểm:** card thật, trình duyệt (mới `cargo check` cho `wasm32`), DirectX 12, Metal; ví dụ `map_quads` chưa mở trong cửa sổ.
- **Nợ: đo thời gian.** Khi không dùng, mã chạy như trước nên chỉ cần lượt đo của mục 8. Khi dùng, so `quads 100000` có `.with_outline(1.0, ..)` ở hai
  bản: không gọi và có gọi `set_quad_edges` (thêm vào `quad_bench` trong bản đo).
