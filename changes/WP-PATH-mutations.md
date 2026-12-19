# WP-PATH b8: bảng đột biến (6.5)

Bảng đầy đủ cho `WP-PATH.md` mục 6.5 và 10 (b8): mỗi đột biến, tệp, chuỗi thay thế CHÍNH XÁC (cũ → mới, thay đúng một
lần khớp), oracle dự kiến (ghi trong kit TRƯỚC lượt chạy), lệnh chạy riêng từng oracle (`--exact`) và kết quả thật. Bộ
vá là [`WP-PATH-mutations/run.py`](WP-PATH-mutations/run.py), dựng theo kit WP-MSAA và WP-GRAD; self-test của bộ phân
loại, điểm vá và tên oracle là [`WP-PATH-mutations/test_classify.py`](WP-PATH-mutations/test_classify.py) (không gọi
cargo, chạy từ gốc repo: `python -m unittest discover -s changes/WP-PATH-mutations -p "test_*.py"`).

Khác kit cũ (docstring của kit ghi đủ):

- Kit tự chép cây vào thư mục tạm NGOÀI repo (`tempfile.mkdtemp`, bỏ `target` và `.git`), vá và chạy cargo ở đó với
  `CARGO_TARGET_DIR` riêng trong bản chép, rồi xoá bản chép (dòng `=== REMOVED ... (exists afterwards: False)` cuối
  log). Cây gọi kit không bị ghi (b8 fix1): thư mục tạm có đường dẫn thật trong repo thì kit dừng trước khi chép
  (`INFRA_ERROR`, `KIT_STATUS=1`); điểm vá có đường dẫn thật ngoài bản chép (symlink của tệp hay thư mục cha trỏ ra
  ngoài; bản chép giữ symlink) thì kit dừng trước lượt nền, không ghi tệp nào; xoá bản chép lỗi thì in `CLEANUP_ERROR` và
  dòng `KIT_STATUS` cuối của log là `KIT_STATUS=1 (cleanup failed)`.
- `KILLED` chỉ khi exit 101, đúng một test chạy và `FAILED`, luồng test panic TẠI một lời gọi `assert!`/`assert_eq!`/
  `assert_ne!`/`assert_matches!`: macro phải bắt đầu đúng ở dòng VÀ CỘT rustc báo, xét trên văn bản đã che chuỗi
  (thường, thô) và comment (`//`, `/* */` lồng nhau) (b8 fix1; trước đó kit tìm macro ở bất kỳ đâu trên dòng). Khẳng
  định đó phải nằm trong MÃ TEST của crate (mọi tệp dưới `tests/`, và ở `src/` phần `#[cfg(test)]` hay cả tệp khi module
  của nó khai dưới `#[cfg(test)]` ở tệp cha, xét lên tới `lib.rs`, bộ quét `tools/rust_scan.py`) VÀ trong tệp oracle đã
  khai (6.5): tệp của hàm test cộng helper dùng chung khai riêng cho oracle đó (`ORACLE_HELPERS`: `path_tests.rs` cho
  `gradient_follows_the_offset`, `golden_cpu.rs` cho golden G-1/G-2). Panic ở `expect`, `unwrap` (kể cả trong biểu thức
  của `assert!`), `panic!` thuần (kể cả `panic!("assert!(..)")`), hay ở `assert*!` của mã sản phẩm là `INFRA_ERROR`.
- Khẳng định của mã test ở tệp NGOÀI danh sách của oracle là `FOREIGN_ASSERT`: báo riêng (`FOREIGN_ASSERTS=` trong log,
  cột kết quả của bảng), không tính là `KILLED`.
- Panic tại `debug_assert*!` là `DEBUG_ASSERT_GAP`: khoảng trống, báo riêng, không tính vào cổng.
- Test in `SKIPPED` (kể cả `SKIPPED-CAPABILITY`) là `INFRA_ERROR`: phần bị bỏ qua không được kiểm.
- Cổng: `KIT_STATUS=0` chỉ khi mọi lượt nền `PASS` và mọi lần chạy oracle dự kiến `KILLED`; ở lượt ĐẦY ĐỦ còn đòi số
  đột biến `KILLED` (mọi oracle dự kiến của nó `KILLED`) ≥ 15. Ngoại lệ: lượt `--only` KHÔNG áp ngưỡng 15 (chỉ đòi mọi
  lần chạy của các đột biến đã chọn `KILLED`), nên `KIT_STATUS=0` của lượt `--only` không phải là cổng 6.5. Log in riêng
  số đột biến (`KILLED_MUTANTS`) và số lần chạy oracle (`ORACLE_RUNS`): một đột biến có thể có nhiều oracle.
- `--compare a.log b.log` chỉ so hai log ĐỦ: mỗi log có dòng `KIT_STATUS`, không khoá (nhãn, test) trùng, đúng tập lần
  chạy dự kiến của tập đột biến của lượt (lượt đầy đủ: 44 nền và 53 lần chạy đột biến), và hai lượt cùng tập đột biến;
  dòng `KIT_STATUS` khác nhau cũng là khác. Không thì in `INVALID ...`, `SAME=unknown`, thoát mã 2 (b8 fix1; trước đó
  hai log rỗng cho `SAME=yes`).

## Đột biến

Kit có 47 đột biến:

- 40 của bảng 6.5 (PA-1 đến PA-44 trừ PA-14, PA-27, PA-39, PA-41).
- 7 thêm, mỗi mã một hành vi bảng không có (đánh số từ PA-45, sau mã lớn nhất của bảng): PA-45 (lọc I-P8 giữ tam giác
  đổi hướng sau snap), PA-46 (cap `Square` thành `Butt`), PA-47 (`miter_limit` nhỏ bị bỏ qua), PA-48 (dịch pixel của
  `offset` không làm tròn về lưới 1/256 px), PA-49 (pass gốc 4 mẫu đi đường P của `R`), PA-50 (`Path::eq` bỏ lối tắt cùng
  `PathId`), PA-51 (cận dưới của khoảng trộn không dời ngưỡng `ε_q`).

Vùng của 6.5 (cột "vùng" của bảng dưới): snap và luật hoà 4, vòng quấn và luật tô 2, nét 3, cache 7, ngân sách và cull
và bộ đếm bỏ 9, offset và làm tròn 1/256 và ghi đỉnh 6, gradient trên path và màu bản ghi 6, MSAA `X4`/`Auto` và đường
P/F 4, damage và bộ đếm so nội dung 4, scissor và clip 2.

Oracle so với cột "Oracle phải đỏ" của 6.5 (b8 fix1, Codex pathb8-r1):

- **PA-1** (ô sao) và **PA-2** (ô zigzag ở 1,25–2x): thêm oracle golden G-1/G-2 của 6.2
  `graphics::path_ref::tests::path_reference_matches_msaa4_and_aliased_goldens` (ảnh `path_msaa4_*`, `path_aliased_*` đã
  duyệt, bốn scale), cạnh oracle CPU cũ (`even_odd_and_non_zero_differ_on_a_nested_same_direction_hole`,
  `stroke_width_scales_with_dpi_and_supports_thin_lines`). Test GPU G-1/G-2 (`path_cells_match_the_aliased_reference`,
  `path_cells_match_the_msaa4_reference`) KHÔNG dùng được làm oracle của hai đột biến này: chúng so ảnh GPU với tham
  chiếu dựng từ CÙNG lưới sản phẩm (`golden_cpu::path_meshes` gọi `fill_mesh`/`stroke_mesh`), nên đột biến ở phép
  tessellation đổi cả hai vế như nhau; golden thì cố định.
- **PA-42**: bản vá truyền hằng `true` cho `pass_samples` tại `msaa_attachments` (`draw.rs`). Đây đúng là cờ "có pass nào
  xin 4 mẫu" của 6.5, không phải hằng sai điều kiện: dòng vá chỉ tới được khi có ít nhất một pass xin nhiều mẫu (`Off`
  trả sớm; `X4` xin 4 mẫu ở mọi pass; `Auto` không lớp nào có path thì `sizes` rỗng và trả sớm; nhánh `Single` trả sớm).
  Self-test `test_pa_42_constant_is_the_any_four_sample_pass_flag` giữ các lối trả sớm đó (đổi cấu trúc thì phải xét lại
  PA-42). Oracle của 6.5 `auto_path_only_in_a_child_viewport_keeps_the_root_single_sampled` gọi thẳng `pass_samples`, không
  qua `msaa_attachments`, nên không thấy đột biến này; kit dùng `auto_gives_attachments_only_to_path_layers` (GPU, kiểm số
  mẫu từng pass và đường của `R`).

Bốn mã của 6.5 KHÔNG có trong kit (không tính, không kiểm ở b8):

- **PA-14** (byte path không vào `LayerBuild::used()`): oracle 6.5 `short_budget_drops_a_path_and_errs` chỉ có một path,
  nên phép nhận chỗ của path đó vẫn cộng byte của chính nó; bỏ byte path khỏi `used()` chỉ lộ khi có lệnh SAU path trong
  cùng lớp. Chưa viết ca hai path, nên không dự đoán được oracle; test đó lại báo sai bằng `panic!` (`INFRA_ERROR` theo
  luật trên).
- **PA-27** (gradient dùng `độ phủ × sample` thay trộn theo bội): vá ở shader WGSL và tham chiếu, không phải một điểm vá.
- **PA-39** (tham chiếu trộn số thực, lượng tử một lần ở cuối): `Frame` giữ ảnh 8 bit sau mỗi lần trộn; đột biến cần
  đổi kiểu dữ liệu của `Frame`, không phải một điểm vá.
- **PA-41** (khoảng trộn chỉ dời ngưỡng ở lần trộn cuối): `blend` không biết lần nào là cuối; cần đổi chữ ký. Thay bằng
  PA-51 (một điểm vá ở `quantize`, cùng oracle `blend_interval_contains_every_rounding`).

## Lượt chạy

Lệnh trên home1 (qua `remote-check.sh`, thư mục chép không có `.git`, adapter llvmpipe, `MACON_REQUIRE_GPU=1`, timeout
1.500 s mỗi lần chạy):

```sh
python3 changes/WP-PATH-mutations/run.py
```

| Lượt | Cây | Kết quả | Việc làm sau lượt |
|---|---|---|---|
| `pathb8-probe` | `0393e87` + kit (38 đột biến) | self-test kit 34 OK, unittest `tools` 282 OK; `--only PA-31,PA-3`: 2/2 đột biến `KILLED` (3/3 lần chạy oracle: PA-3 có hai oracle), `KIT_STATUS=0` của lượt `--only` (không áp ngưỡng 15, không phải cổng 6.5) | đo thời gian: dựng lại binary `lib` sau một vá khoảng 18 s |
| `pathb8-mut1` | như trên, cả kit | **nền đỏ**: `random_paths_match_the_reference_at_1x` (oracle của PA-12) in `SKIPPED-CAPABILITY` (phần 4 mẫu, llvmpipe lọt scissor) ⇒ `INFRA_ERROR`; `KIT_STATUS=1`, không đột biến nào chạy | thêm test `path_clips_at_one_sample`; thêm 9 đột biến (PA-4, 6, 9, 11, 13, 34, 37, 43, 51) |
| `pathb8-mut2` | `0393e87` + kit (47) + `path_clips_at_one_sample` | nền 41/41 `PASS`; `KILLED` 44/47; PA-11 `SURVIVED`, PA-30 `SURVIVED`, PA-49 `DEBUG_ASSERT_GAP`; 954 s; `KIT_STATUS=1` | xem "Phân tích" |
| `pathb8-pa11`, `pathb8-pa11b` | cây gốc với PA-11 vá bằng `sed` (không qua kit) | mọi test `offscreen::path`, `graphics::path`, `gpu::path` của `lib` qua trừ bốn test `random_paths_match_the_reference_at_*` (đỏ ở `random.rs:809`); `path_random` của binary `offscreen` 3/3 qua | thêm test `folded_stroke_draws_triangles_of_both_orientations` |
| `pathb8-fold` | cây gốc + test mới, rồi PA-11 bằng `sed` | test mới xanh trên cây gốc, **đỏ** dưới PA-11 (`path_tests.rs:142`, 36 pixel lệch) | đổi oracle PA-11 |
| `pathb8-mut3` | cây cuối (kit 47, hai test mới) | **`KILLED` 47/47**, nền 43/43 `PASS`, 51 lần chạy oracle dự kiến đều `KILLED`; 0 `SURVIVED`, 0 `DEBUG_ASSERT_GAP`, 0 `INFRA_ERROR`; 991 s; `KIT_STATUS=0`, `REMOTE_EXIT=0` | bảng dưới |
| `pathb8-mut4` | như `pathb8-mut3` | **`KILLED` 47/47**, nền 43/43 `PASS`, 51/51 lần chạy `KILLED`; 948 s; `KIT_STATUS=0`, `REMOTE_EXIT=0` | `run.py --compare` hai log: `SAME=yes (0 differences)` (loại và chỗ panic của cả 94 lần chạy) |
| `pathb8-fix1-red` | `61a754b` + self-test mới của b8 fix1 (kit cũ) | self-test kit: 49 test, 16 đỏ và 7 lỗi đúng chỗ phản ví dụ của Codex pathb8-r1 (cột panic, tệp oracle, log rỗng/cắt/trùng, symlink, TMPDIR trong repo, dọn lỗi; hai probe tạm của `CleanupTest` cũ: tệp PID chưa có khi cháu chậm, cháu `setsid` còn sống sau test) | sửa kit |
| `pathb8-fix1-selftest` | kit b8 fix1 | self-test kit **47 OK** (34 cũ + 13 mới) | — |
| `pathb8-fix1-mut1` | kit b8 fix1 (`68d1604`, 47 đột biến, PA-1 và PA-2 thêm oracle golden) | **`KILLED` 47/47**, nền 44/44 `PASS`, 53/53 lần chạy `KILLED`; 0 `FOREIGN_ASSERT`, 0 `DEBUG_ASSERT_GAP`, 0 `SURVIVED`, 0 `INFRA_ERROR`; 997 s; `KIT_STATUS=0`, `REMOTE_EXIT=0` | bảng dưới |
| `pathb8-fix1-mut2` | như `pathb8-fix1-mut1` | **`KILLED` 47/47**, nền 44/44 `PASS`, 53/53 lần chạy `KILLED`; 953 s; `KIT_STATUS=0`, `REMOTE_EXIT=0` | `pathb8-fix1-compare`: `run.py --compare` hai log `SAME=yes (0 differences)`, mã 0 (loại và chỗ panic của 97 lần chạy và dòng `KIT_STATUS`); cùng lượt, log lượt 2 cắt ở dòng 300 cho `INVALID ...`, `SAME=unknown`, mã 2 |

Cây của `pathb8-mut3`/`mut4` là cây làm việc trên `0393e87` trước khi commit; nội dung kit và hai test bằng các commit
của b8 (mục 10 của `WP-PATH.md`).

So với `pathb8-mut3`/`mut4` (kit trước b8 fix1): không đột biến nào đổi trạng thái. Bộ phân loại mới (cột panic,
tệp oracle đã khai) xếp lại 51 lần chạy cũ đều là `KILLED`, cùng khẳng định: 47 cùng tệp:dòng, 4 (PA-19, PA-20, PA-30,
PA-50, ở `path_tests.rs` 1169, 1214, 1262) dời xuống một dòng vì comment của test nét gập (dòng 513–518) dài thêm một
dòng ở b8 fix1. Thêm 2 lần chạy (oracle golden của PA-1, PA-2), đều `KILLED` ở `golden_cpu.rs:145` (`check`): PA-1
ở `path_msaa4_1x.png` (196 pixel lệch quá 1, cho phép 48), PA-2 ở `path_msaa4_1_25x.png` (463 pixel, cho phép 75; ở 1x
độ rộng không đổi nên golden 1x qua). PA-23 đỏ ở `path_tests.rs:142` (`assert_exact`): helper khai cho oracle đó, vẫn
`KILLED`. Nền thêm 1 oracle (44).

## Phân tích các lần không `KILLED`

- **PA-11** (`cull_mode: Back`), `pathb8-mut2`: `path_cells_match_the_aliased_reference` **SURVIVED**. Không phải đột biến
  tương đương: bốn test ngẫu nhiên đỏ (`pathb8-pa11`), ở các ca nét (ca 13 của render 1, ca 19 của render 2 ở 1x): ảnh
  GPU nhạt hơn tham chiếu ở chỗ nét tự chồng, vì lưới nét gập có tam giác ngược hướng mà pipeline bỏ đi. Golden và các
  test có tên khác vẫn qua dưới đột biến (thực nghiệm `pathb8-pa11`; không đếm hướng tam giác của các lưới đó). Bộ ngẫu
  nhiên in
  `SKIPPED-CAPABILITY` trên llvmpipe nên không làm oracle được. **Lỗ test thật, đã thêm test**
  `offscreen::path_tests::folded_stroke_draws_triangles_of_both_orientations`: nét trong suốt rộng 10 px quanh đa giác 12
  cạnh bán kính 3 px; tiền đề (CPU) lưới có tam giác cả hai hướng; so tham chiếu cùng lưới. Đỏ trước với đột biến
  (`pathb8-fold`), xanh trên cây gốc.
- **PA-30** (`record_leaf` của path không có biên), `pathb8-mut2`: `retained_equals_direct_with_paths_off` **SURVIVED**.
  **Dự đoán sai**: bản này chưa bật đường P (`PathCaps::default()`), F luôn vẽ cả khung nên damage không đổi ảnh. Damage
  có oracle riêng: `path_geometry_alone_damages_old_and_new_mesh_bounds` (đỏ ở `assert_eq!` của `damage.raw` trong
  `pathb8-mut3`). Đổi oracle, không thêm test.
- **PA-49** (pass gốc 4 mẫu đi đường P), `pathb8-mut2`: `a_four_sample_root_pass_never_takes_the_partial_path` chỉ đỏ ở
  `debug_assert!` của `draw.rs:907` (kế hoạch khung bị `validate` từ chối) ⇒ `DEBUG_ASSERT_GAP`. **Dự đoán sai**, không
  phải khoảng trống: bộ chọn đường có test thuần CPU `gpu::retained::tests::root_samples_decide_the_retained_path` và
  `selector_branches`, đỏ ở `assert_eq!` (`retained/tests.rs` 960 và 773) trong `pathb8-mut3`. Đổi oracle. Test GPU kia
  không thể đỏ ở khẳng định của nó dưới đột biến này khi build có `debug_assert` (bản release lùi kế hoạch và đếm
  `plan_fallbacks`, chỉ test thấy).
- **PA-12** (scissor cả đích), `pathb8-mut1`: oracle cũ `random_paths_match_the_reference_at_1x` in
  `SKIPPED-CAPABILITY` ngay trên cây gốc. Phần `Off` của `path_clips_at_four_samples` báo sai bằng `panic!`
  (`classify_scene(..).unwrap_or_else(|e| panic!(..))`), cũng không dùng được. **Thêm test**
  `offscreen::path_msaa_tests::path_clips_at_one_sample` (`Off`, bốn scale, năm ô clip của `msaa_tests` cộng hai cảnh hai
  clip rời liên tiếp trong cùng lớp, khẳng định bằng `assert!`): oracle của PA-12 và PA-13, cả hai đỏ ở `pathb8-mut2`
  (đỏ trước: test mới chạy trên cây đột biến trước khi có ở commit nào).

Không đột biến nào được xếp là tương đương.

## Thời gian

`pathb8-fix1-mut1`: 997 s, `pathb8-fix1-mut2`: 953 s, cho 44 lượt nền và 53 lần chạy oracle dự kiến.
`pathb8-mut3`: 991 s, `pathb8-mut4`: 948 s, cho 43 lượt nền và 51 lần chạy oracle dự kiến (mỗi lần chạy đột biến gồm
dựng lại binary test sau vá, khoảng 18–20 s). `pathb8-mut2`: 954 s.

## Kết quả lượt `pathb8-fix1-mut1`

Phần dưới đây sinh bằng `python3 changes/WP-PATH-mutations/run.py --report <log của lượt>` (chạy trên home1), không
sửa tay. Bảng của lượt `pathb8-mut3` (kit trước b8 fix1) nằm trong lịch sử git của tệp này.

Đếm theo loại (lần chạy oracle dự kiến trên đột biến): `KILLED` 53.

## Bảng tóm tắt

| đột biến | vùng | mô tả | oracle | kết quả | chỗ đỏ |
|---|---|---|---|---|---|
| PA-31 | snap, luật hoà | Tham chiếu coi điểm trên cạnh là "trong" ở mọi cạnh (bỏ luật hoà top-left) | `graphics::path_ref::tests::shared_diagonal_counts_each_centre_once` | `KILLED` | `src/graphics/path_ref.rs:1754` |
| PA-38 | snap, luật hoà | Hàm cạnh của tham chiếu dùng `i64` quấn vòng thay `i128` | `graphics::path_ref::tests::edge_function_is_exact_at_the_coordinate_limit` | `KILLED` | `src/graphics/path_ref.rs:1963` |
| PA-45 | snap, luật hoà | Lọc I-P8 giữ cả tam giác đổi hướng sau snap 1/256 px | `graphics::path::tests::fill_meshes_keep_one_orientation_after_snapping` | `KILLED` | `src/graphics/path.rs:3115` |
| PA-37 | snap, luật hoà | Cạnh dùng hai lần luôn là cạnh trong, không xét phía | `graphics::path_ref::tests::same_side_shared_edge_is_a_boundary_edge` | `KILLED` | `src/graphics/path_ref.rs:1899` |
| PA-11 | vòng quấn, luật tô | Pipeline path bỏ mặt sau (`cull_mode: Back`) | `offscreen::path_tests::folded_stroke_draws_triangles_of_both_orientations` | `KILLED` | `src/offscreen/path_tests.rs:142` |
| PA-1 | vòng quấn, luật tô | Đổi chỗ ánh xạ `NonZero`/`EvenOdd` sang lyon | `graphics::path::tests::even_odd_and_non_zero_differ_on_a_nested_same_direction_hole` | `KILLED` | `src/graphics/path.rs:1773` |
| PA-1 | vòng quấn, luật tô | Đổi chỗ ánh xạ `NonZero`/`EvenOdd` sang lyon | `graphics::path_ref::tests::path_reference_matches_msaa4_and_aliased_goldens` | `KILLED` | `src/graphics/golden_cpu.rs:145` |
| PA-2 | nét: join, cap, miter, độ rộng | Không nhân `scale` vào độ rộng nét | `graphics::path::tests::stroke_width_scales_with_dpi_and_supports_thin_lines` | `KILLED` | `src/graphics/path.rs:1879` |
| PA-2 | nét: join, cap, miter, độ rộng | Không nhân `scale` vào độ rộng nét | `graphics::path_ref::tests::path_reference_matches_msaa4_and_aliased_goldens` | `KILLED` | `src/graphics/golden_cpu.rs:145` |
| PA-46 | nét: join, cap, miter, độ rộng | Đầu nét `Square` thành `Butt` | `graphics::path::tests::stroke_line_area_depends_on_cap` | `KILLED` | `src/graphics/path.rs:1868` |
| PA-47 | nét: join, cap, miter, độ rộng | Bỏ qua `miter_limit` nhỏ (lyon luôn nhận giới hạn ≥ 50) | `graphics::path::tests::miter_over_the_limit_becomes_a_bevel` | `KILLED` | `src/graphics/path.rs:1902` |
| PA-5 | cache: trúng, thu hồi | Khoá cache bỏ `scale` | `gpu::path::tests::cache_key_separates_scale_and_style` | `KILLED` | `src/gpu/path.rs:1227` |
| PA-6 | cache: trúng, thu hồi | Khoá cache bỏ kiểu (tô, nét và mọi thông số nét chung một mục) | `gpu::path::tests::cache_key_separates_scale_and_style` | `KILLED` | `src/gpu/path.rs:1227` |
| PA-7 | cache: trúng, thu hồi | Bỏ thu hồi LRU (cache vượt trần) | `gpu::path::tests::cache_stays_within_cap_or_working_set` | `KILLED` | `src/gpu/path.rs:2064` |
| PA-32 | cache: trúng, thu hồi | LRU thu hồi cả mục dùng ở khung này (bỏ ghim) | `gpu::path::tests::an_oversized_mesh_does_not_starve_the_next_path` | `KILLED` | `src/gpu/path.rs:2342` |
| PA-29 | cache: trúng, thu hồi | Kết quả `Err` của tessellation không vào cache | `gpu::path::tests::failed_tessellation_is_cached_and_not_rerun` | `KILLED` | `src/gpu/path.rs:1709` |
| PA-33 | cache: trúng, thu hồi | Khoá bằng địa chỉ dữ liệu (móc `cache_address`) thay `PathId` | `gpu::path::tests::a_new_path_never_hits_a_dead_paths_entry` | `KILLED` | `src/gpu/path.rs:1265` |
| PA-44 | cache: trúng, thu hồi | Mục lỗi và mục cỡ tính 0 byte vào cache | `gpu::path::tests::pinned_error_and_size_entries_are_charged` | `KILLED` | `src/gpu/path.rs:1728` |
| PA-28 | ngân sách, cull, bộ đếm bỏ | Bỏ ngân sách công cộng dồn của khung (mọi path trượt đều chạy) | `gpu::path::tests::frame_budget_defers_misses_and_counts_them` | `KILLED` | `src/gpu/path.rs:2229` |
| PA-35 | ngân sách, cull, bộ đếm bỏ | Bỏ ngoại lệ `DEFER_MAX` (path bị hoãn lâu không được miễn) | `gpu::path::tests::a_changing_list_does_not_starve_an_old_miss` | `KILLED` | `src/gpu/path.rs:2405` |
| PA-36 | ngân sách, cull, bộ đếm bỏ | Bỏ van redraw (xin khung tiếp mãi khi còn path hoãn) | `gpu::path::tests::new_paths_every_frame_still_stop_the_valve` | `KILLED` | `src/gpu/path.rs:2554` |
| PA-17 | ngân sách, cull, bộ đếm bỏ | Cull nét không nở theo độ rộng nét | `gpu::path::tests::culled_path_is_never_tessellated` | `KILLED` | `src/gpu/path.rs:1400` |
| PA-18 | ngân sách, cull, bộ đếm bỏ | Không nâng tolerance cho path rất lớn | `gpu::path::tests::huge_path_gets_a_coarser_tolerance_not_an_error` | `KILLED` | `src/gpu/path.rs:1342` |
| PA-34 | ngân sách, cull, bộ đếm bỏ | Đếm cặp không dừng theo ngân sách còn lại (chạy hết rồi mới tính công) | `graphics::path::tests::overlap_count_stops_at_the_remaining_budget` | `KILLED` | `src/graphics/path.rs:2823` |
| PA-43 | ngân sách, cull, bộ đếm bỏ | Bước 3 của ngân sách so cả `u` (công kiểm đã tiêu cộng `u_lyon`) thay vì chỉ `u_lyon` | `gpu::path::tests::a_miss_is_deferred_only_for_the_work_left` | `KILLED` | `src/gpu/path.rs:2290` |
| PA-15 | ngân sách, cull, bộ đếm bỏ | Path bỏ vì ngân sách không cộng `over_budget` (offscreen phải `Err`) | `path_random::out_of_domain_paths_are_dropped_and_counted` | `KILLED` | `tests/offscreen/path_random.rs:343` |
| PA-16 | ngân sách, cull, bộ đếm bỏ | `InvalidPath` cộng `over_budget` | `path_random::out_of_domain_paths_are_dropped_and_counted` | `KILLED` | `tests/offscreen/path_random.rs:363` |
| PA-3 | offset, làm tròn 1/256, ghi đỉnh | Bỏ `offset` khi ghi đỉnh | `gpu::path::tests::vertices_carry_the_offset_and_rebased_indices` | `KILLED` | `src/gpu/path.rs:1653` |
| PA-3 | offset, làm tròn 1/256, ghi đỉnh | Bỏ `offset` khi ghi đỉnh | `offscreen::path_tests::offset_moves_the_mesh_not_the_cache` | `KILLED` | `src/offscreen/path_tests.rs:142` |
| PA-4 | offset, làm tròn 1/256, ghi đỉnh | Cộng `offset` hai lần khi ghi đỉnh | `gpu::path::tests::vertices_carry_the_offset_and_rebased_indices` | `KILLED` | `src/gpu/path.rs:1653` |
| PA-4 | offset, làm tròn 1/256, ghi đỉnh | Cộng `offset` hai lần khi ghi đỉnh | `offscreen::path_tests::offset_moves_the_mesh_not_the_cache` | `KILLED` | `src/offscreen/path_tests.rs:142` |
| PA-48 | offset, làm tròn 1/256, ghi đỉnh | Dịch pixel của `offset` không làm tròn về lưới 1/256 px | `graphics::path_ref::tests::fill_overlaps_at_odd_offsets_are_the_recorded_ones` | `KILLED` | `src/graphics/path_ref.rs:2665` |
| PA-25 | offset, làm tròn 1/256, ghi đỉnh | NDC không lật trục y | `offscreen::path_tests::path_cells_match_the_aliased_reference` | `KILLED` | `src/offscreen/path_tests.rs:142` |
| PA-8 | offset, làm tròn 1/256, ghi đỉnh | Không cộng gốc chỉ số của path thứ hai trong lớp | `offscreen::path_tests::two_paths_share_one_draw_and_keep_colours` | `KILLED` | `src/offscreen/path_tests.rs:508` |
| PA-9 | offset, làm tròn 1/256, ghi đỉnh | Chỉ số bản ghi của đỉnh lệch một bản ghi (path dùng màu của path sau) | `offscreen::path_tests::two_paths_share_one_draw_and_keep_colours` | `KILLED` | `src/offscreen/path_tests.rs:507` |
| PA-23 | gradient trên path, màu bản ghi | Gradient không dịch theo `offset` | `offscreen::path_paint_tests::gradient_follows_the_offset` | `KILLED` | `src/offscreen/path_tests.rs:142` |
| PA-24 | gradient trên path, màu bản ghi | Gradient lùi vẽ trong suốt thay `color` | `offscreen::path_paint_tests::path_gradient_falls_back_to_colour` | `KILLED` | `src/offscreen/path_paint_tests.rs:281` |
| PA-26 | gradient trên path, màu bản ghi | Kiểm chỗ bản ghi đòi 31 B thay 32 B | `offscreen::path_paint_tests::paint_buffer_with_31_bytes_left_drops_the_path` | `KILLED` | `src/offscreen/path_paint_tests.rs:539` |
| PA-10 | gradient trên path, màu bản ghi | Màu bản ghi không nhân alpha | `offscreen::path_tests::many_faint_layers_stay_in_the_blend_interval` | `KILLED` | `src/offscreen/path_tests.rs:142` |
| PA-21 | MSAA X4/Auto, đường P/F của R | `Auto` bỏ qua cờ có path (mọi pass 4 mẫu) | `offscreen::path_msaa_tests::auto_gives_attachments_only_to_path_layers` | `KILLED` | `src/offscreen/path_msaa_tests.rs:843` |
| PA-22 | MSAA X4/Auto, đường P/F của R | `Auto` không đặt cờ (pass có path vẽ 1 mẫu) | `offscreen::path_msaa_tests::path_cells_match_the_msaa4_reference` | `KILLED` | `src/offscreen/path_msaa_tests.rs:204` |
| PA-42 | MSAA X4/Auto, đường P/F của R | Bộ chọn đường nhận "có pass 4 mẫu" thay số mẫu của pass gốc | `offscreen::path_msaa_tests::auto_gives_attachments_only_to_path_layers` | `KILLED` | `src/offscreen/path_msaa_tests.rs:855` |
| PA-49 | MSAA X4/Auto, đường P/F của R | Pass gốc 4 mẫu được đi đường P của `R` | `gpu::retained::tests::root_samples_decide_the_retained_path` | `KILLED` | `src/gpu/retained/tests.rs:960` |
| PA-49 | MSAA X4/Auto, đường P/F của R | Pass gốc 4 mẫu được đi đường P của `R` | `gpu::retained::tests::selector_branches` | `KILLED` | `src/gpu/retained/tests.rs:773` |
| PA-19 | damage, bộ đếm so nội dung | Biên damage là hộp điểm điều khiển, không nở theo nét | `offscreen::path_tests::changed_path_in_segment_damages_only_its_bounds` | `KILLED` | `src/offscreen/path_tests.rs:1170` |
| PA-20 | damage, bộ đếm so nội dung | `Path::eq` trả `true` khi khác `PathId` mà không so nội dung | `offscreen::path_tests::path_geometry_alone_damages_old_and_new_mesh_bounds` | `KILLED` | `src/offscreen/path_tests.rs:1215` |
| PA-20 | damage, bộ đếm so nội dung | `Path::eq` trả `true` khi khác `PathId` mà không so nội dung | `graphics::path::tests::equality_uses_the_id_first_then_the_content` | `KILLED` | `src/graphics/path.rs:2761` |
| PA-50 | damage, bộ đếm so nội dung | `Path::eq` bỏ lối tắt cùng `PathId` (so nội dung cả path giữ nguyên) | `offscreen::path_tests::unchanged_path_arc_skips_content_compare` | `KILLED` | `src/offscreen/path_tests.rs:1263` |
| PA-30 | damage, bộ đếm so nội dung | Path đã vẽ báo damage `None` (`record_leaf` không có biên) | `offscreen::path_tests::path_geometry_alone_damages_old_and_new_mesh_bounds` | `KILLED` | `src/offscreen/path_tests.rs:1215` |
| PA-12 | scissor, clip | Lượt `Path` không đặt scissor của clip (scissor cả đích) | `offscreen::path_msaa_tests::path_clips_at_one_sample` | `KILLED` | `src/offscreen/path_msaa_tests.rs:452` |
| PA-13 | scissor, clip | Gộp lượt `Path` qua chỗ đổi clip (lượt sau dùng scissor của lượt trước) | `offscreen::path_msaa_tests::path_clips_at_one_sample` | `KILLED` | `src/offscreen/path_msaa_tests.rs:452` |
| PA-40 | gradient trên path, màu bản ghi | Tham chiếu lưu alpha bằng mã sRGB | `graphics::path_ref::tests::alpha_channel_is_stored_linear` | `KILLED` | `src/graphics/path_ref.rs:2091` |
| PA-51 | gradient trên path, màu bản ghi | Cận dưới của khoảng trộn không dời ngưỡng `ε_q` (`Round::Lo` làm tròn gần nhất) | `graphics::path_ref::tests::blend_interval_contains_every_rounding` | `KILLED` | `src/graphics/path_ref.rs:2005` |

## Lượt nền (cây không đột biến)

| oracle | nhị phân | exit | loại | giây | dòng `test result` |
|---|---|---:|---|---:|---|
| `gpu::path::tests::cache_key_separates_scale_and_style` | `lib` | 0 | `PASS` | 48 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s` |
| `gpu::path::tests::cache_stays_within_cap_or_working_set` | `lib` | 0 | `PASS` | 1 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.41s` |
| `gpu::path::tests::an_oversized_mesh_does_not_starve_the_next_path` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s` |
| `gpu::path::tests::failed_tessellation_is_cached_and_not_rerun` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.21s` |
| `gpu::path::tests::a_new_path_never_hits_a_dead_paths_entry` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s` |
| `gpu::path::tests::pinned_error_and_size_entries_are_charged` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.01s` |
| `gpu::path::tests::frame_budget_defers_misses_and_counts_them` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s` |
| `gpu::path::tests::a_changing_list_does_not_starve_an_old_miss` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.01s` |
| `gpu::path::tests::new_paths_every_frame_still_stop_the_valve` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s` |
| `gpu::path::tests::culled_path_is_never_tessellated` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s` |
| `gpu::path::tests::huge_path_gets_a_coarser_tolerance_not_an_error` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.01s` |
| `gpu::path::tests::vertices_carry_the_offset_and_rebased_indices` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s` |
| `gpu::path::tests::a_miss_is_deferred_only_for_the_work_left` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s` |
| `graphics::path::tests::even_odd_and_non_zero_differ_on_a_nested_same_direction_hole` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s` |
| `graphics::path::tests::stroke_width_scales_with_dpi_and_supports_thin_lines` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s` |
| `graphics::path::tests::stroke_line_area_depends_on_cap` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s` |
| `graphics::path::tests::miter_over_the_limit_becomes_a_bevel` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s` |
| `graphics::path::tests::fill_meshes_keep_one_orientation_after_snapping` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s` |
| `graphics::path::tests::equality_uses_the_id_first_then_the_content` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s` |
| `graphics::path::tests::overlap_count_stops_at_the_remaining_budget` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s` |
| `graphics::path_ref::tests::shared_diagonal_counts_each_centre_once` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.03s` |
| `graphics::path_ref::tests::edge_function_is_exact_at_the_coordinate_limit` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.01s` |
| `graphics::path_ref::tests::alpha_channel_is_stored_linear` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s` |
| `graphics::path_ref::tests::fill_overlaps_at_odd_offsets_are_the_recorded_ones` | `lib` | 0 | `PASS` | 18 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 18.07s` |
| `graphics::path_ref::tests::same_side_shared_edge_is_a_boundary_edge` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s` |
| `graphics::path_ref::tests::blend_interval_contains_every_rounding` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.13s` |
| `graphics::path_ref::tests::path_reference_matches_msaa4_and_aliased_goldens` | `lib` | 0 | `PASS` | 1 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.43s` |
| `offscreen::path_tests::path_cells_match_the_aliased_reference` | `lib` | 0 | `PASS` | 1 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.33s` |
| `offscreen::path_tests::many_faint_layers_stay_in_the_blend_interval` | `lib` | 0 | `PASS` | 1 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.49s` |
| `offscreen::path_tests::two_paths_share_one_draw_and_keep_colours` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.14s` |
| `offscreen::path_tests::folded_stroke_draws_triangles_of_both_orientations` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.14s` |
| `offscreen::path_tests::offset_moves_the_mesh_not_the_cache` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.17s` |
| `offscreen::path_tests::changed_path_in_segment_damages_only_its_bounds` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.14s` |
| `offscreen::path_tests::path_geometry_alone_damages_old_and_new_mesh_bounds` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.14s` |
| `offscreen::path_tests::unchanged_path_arc_skips_content_compare` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.15s` |
| `offscreen::path_msaa_tests::auto_gives_attachments_only_to_path_layers` | `lib` | 0 | `PASS` | 1 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.46s` |
| `offscreen::path_msaa_tests::path_cells_match_the_msaa4_reference` | `lib` | 0 | `PASS` | 3 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 2.70s` |
| `offscreen::path_msaa_tests::path_clips_at_one_sample` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.28s` |
| `offscreen::path_paint_tests::gradient_follows_the_offset` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.24s` |
| `offscreen::path_paint_tests::path_gradient_falls_back_to_colour` | `lib` | 0 | `PASS` | 1 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.56s` |
| `offscreen::path_paint_tests::paint_buffer_with_31_bytes_left_drops_the_path` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.15s` |
| `gpu::retained::tests::root_samples_decide_the_retained_path` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s` |
| `gpu::retained::tests::selector_branches` | `lib` | 0 | `PASS` | 0 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s` |
| `path_random::out_of_domain_paths_are_dropped_and_counted` | `offscreen` | 0 | `PASS` | 7 | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 56 filtered out; finished in 2.03s` |

## Đột biến

### PA-31: Tham chiếu coi điểm trên cạnh là "trong" ở mọi cạnh (bỏ luật hoà top-left)

Vùng: snap, luật hoà.

Tệp `crates/macon-engine/src/graphics/path_ref.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        e > 0 || (e == 0 && owns_edge(u, v))
+        e > 0 || e == 0
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact graphics::path_ref::tests::shared_diagonal_counts_each_centre_once --nocapture`: **KILLED** (assertion at crates/macon-engine/src/graphics/path_ref.rs:1754), exit 101, chạy 1 test: có, 19 s.

  ```
  thread 'graphics::path_ref::tests::shared_diagonal_counts_each_centre_once' (823668) panicked at crates/macon-engine/src/graphics/path_ref.rs:1754:25:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'graphics::path_ref::tests::shared_diagonal_counts_each_centre_once' (823668) panicked at crates/macon-engine/src/graphics/path_ref.rs:1754:25:
  assertion `left == right` failed: 2 [0, 1, 2, 0, 2, 3] Aliased (0, 0) mẫu 0
    left: 2
   right: 1
  ```

### PA-38: Hàm cạnh của tham chiếu dùng `i64` quấn vòng thay `i128`

Vùng: snap, luật hoà.

Tệp `crates/macon-engine/src/graphics/path_ref.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    d(b[0], a[0]) * d(p[1], a[1]) - d(b[1], a[1]) * d(p[0], a[0])
+    let _ = d;
+    i128::from(
+        (b[0].wrapping_sub(a[0]))
+            .wrapping_mul(p[1].wrapping_sub(a[1]))
+            .wrapping_sub((b[1].wrapping_sub(a[1])).wrapping_mul(p[0].wrapping_sub(a[0]))),
+    )
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact graphics::path_ref::tests::edge_function_is_exact_at_the_coordinate_limit --nocapture`: **KILLED** (assertion at crates/macon-engine/src/graphics/path_ref.rs:1963), exit 101, chạy 1 test: có, 19 s.

  ```
  thread 'graphics::path_ref::tests::edge_function_is_exact_at_the_coordinate_limit' (823947) panicked at crates/macon-engine/src/graphics/path_ref.rs:1963:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'graphics::path_ref::tests::edge_function_is_exact_at_the_coordinate_limit' (823947) panicked at crates/macon-engine/src/graphics/path_ref.rs:1963:13:
  Msaa4
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test graphics::path_ref::tests::edge_function_is_exact_at_the_coordinate_limit ... FAILED
  ```

### PA-45: Lọc I-P8 giữ cả tam giác đổi hướng sau snap 1/256 px

Vùng: snap, luật hoà.

Tệp `crates/macon-engine/src/graphics/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if o == 0 || (o > 0) == positive {
+        if o == 0 || (o > 0) == positive || cfg!(all()) {
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact graphics::path::tests::fill_meshes_keep_one_orientation_after_snapping --nocapture`: **KILLED** (assertion at crates/macon-engine/src/graphics/path.rs:3115), exit 101, chạy 1 test: có, 18 s.

  ```
  thread 'graphics::path::tests::fill_meshes_keep_one_orientation_after_snapping' (824193) panicked at crates/macon-engine/src/graphics/path.rs:3115:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'graphics::path::tests::fill_meshes_keep_one_orientation_after_snapping' (824193) panicked at crates/macon-engine/src/graphics/path.rs:3115:13:
  NonZero 1.25: [1, -1]
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test graphics::path::tests::fill_meshes_keep_one_orientation_after_snapping ... FAILED
  ```

### PA-37: Cạnh dùng hai lần luôn là cạnh trong, không xét phía

Vùng: snap, luật hoà.

Tệp `crates/macon-engine/src/graphics/path_ref.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                        if side(*w0) != side(*w1) {
+                        if side(*w0) != side(*w1) || cfg!(all()) {
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact graphics::path_ref::tests::same_side_shared_edge_is_a_boundary_edge --nocapture`: **KILLED** (assertion at crates/macon-engine/src/graphics/path_ref.rs:1899), exit 101, chạy 1 test: có, 18 s.

  ```
  thread 'graphics::path_ref::tests::same_side_shared_edge_is_a_boundary_edge' (824434) panicked at crates/macon-engine/src/graphics/path_ref.rs:1899:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'graphics::path_ref::tests::same_side_shared_edge_is_a_boundary_edge' (824434) panicked at crates/macon-engine/src/graphics/path_ref.rs:1899:9:
  assertion `left == right` failed
    left: Interior
   right: SameSide
  ```

### PA-11: Pipeline path bỏ mặt sau (`cull_mode: Back`)

Vùng: vòng quấn, luật tô.

Tệp `crates/macon-engine/src/gpu/pipeline.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            topology: wgpu::PrimitiveTopology::TriangleList,
-            cull_mode: None,
+            topology: wgpu::PrimitiveTopology::TriangleList,
+            cull_mode: Some(wgpu::Face::Back),
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::path_tests::folded_stroke_draws_triangles_of_both_orientations --nocapture`: **KILLED** (assertion at crates/macon-engine/src/offscreen/path_tests.rs:142), exit 101, chạy 1 test: có, 19 s.

  ```
  thread 'offscreen::path_tests::folded_stroke_draws_triangles_of_both_orientations' (824702) panicked at crates/macon-engine/src/offscreen/path_tests.rs:142:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.19s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::path_tests::folded_stroke_draws_triangles_of_both_orientations' (824702) panicked at crates/macon-engine/src/offscreen/path_tests.rs:142:5:
  nét gập: 36 pixel lệch, đầu: [(18, 11, [46, 112, 202, 255], [49, 120, 216, 255]), (13, 12, [46, 112, 202, 255], [49, 120, 216, 255]), (15, 12, [46, 112, 202, 255], [49, 120, 216, 255]), (17, 12, [46, 112, 202, 255], [49, 120, 216, 255]), (11, 13, [46, 112, 202, 255], [49, 120, 216, 255]), (14, 13, [46, 112, 202, 255], [49, 120, 216, 255]), (15, 13, [46, 112, 202, 255], [49, 120, 216, 255]), (19, 13, [46, 112, 202, 255], [49, 120, 216, 255])]
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::path_tests::folded_stroke_draws_triangles_of_both_orientations ... FAILED
  ```

### PA-1: Đổi chỗ ánh xạ `NonZero`/`EvenOdd` sang lyon

Vùng: vòng quấn, luật tô.

Tệp `crates/macon-engine/src/graphics/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                    FillRule::NonZero => lyon::path::FillRule::NonZero,
-                    FillRule::EvenOdd => lyon::path::FillRule::EvenOdd,
+                    FillRule::NonZero => lyon::path::FillRule::EvenOdd,
+                    FillRule::EvenOdd => lyon::path::FillRule::NonZero,
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact graphics::path::tests::even_odd_and_non_zero_differ_on_a_nested_same_direction_hole --nocapture`: **KILLED** (assertion at crates/macon-engine/src/graphics/path.rs:1773), exit 101, chạy 1 test: có, 18 s.

  ```
  thread 'graphics::path::tests::even_odd_and_non_zero_differ_on_a_nested_same_direction_hole' (825006) panicked at crates/macon-engine/src/graphics/path.rs:1773:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'graphics::path::tests::even_odd_and_non_zero_differ_on_a_nested_same_direction_hole' (825006) panicked at crates/macon-engine/src/graphics/path.rs:1773:9:
  8400
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test graphics::path::tests::even_odd_and_non_zero_differ_on_a_nested_same_direction_hole ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact graphics::path_ref::tests::path_reference_matches_msaa4_and_aliased_goldens --nocapture`: **KILLED** (assertion at crates/macon-engine/src/graphics/golden_cpu.rs:145), exit 101, chạy 1 test: có, 0 s.

  ```
  thread 'graphics::path_ref::tests::path_reference_matches_msaa4_and_aliased_goldens' (825019) panicked at crates/macon-engine/src/graphics/golden_cpu.rs:145:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.06s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'graphics::path_ref::tests::path_reference_matches_msaa4_and_aliased_goldens' (825019) panicked at crates/macon-engine/src/graphics/golden_cpu.rs:145:5:
  path_msaa4_1x.png: 196 pixels differ by more than 1 (allowed 48), worst 216
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test graphics::path_ref::tests::path_reference_matches_msaa4_and_aliased_goldens ... FAILED
  ```

### PA-2: Không nhân `scale` vào độ rộng nét

Vùng: nét: join, cap, miter, độ rộng.

Tệp `crates/macon-engine/src/graphics/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    let width = checked.width * scale;
+    let width = checked.width;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact graphics::path::tests::stroke_width_scales_with_dpi_and_supports_thin_lines --nocapture`: **KILLED** (assertion at crates/macon-engine/src/graphics/path.rs:1879), exit 101, chạy 1 test: có, 18 s.

  ```
  thread 'graphics::path::tests::stroke_width_scales_with_dpi_and_supports_thin_lines' (825239) panicked at crates/macon-engine/src/graphics/path.rs:1879:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'graphics::path::tests::stroke_width_scales_with_dpi_and_supports_thin_lines' (825239) panicked at crates/macon-engine/src/graphics/path.rs:1879:9:
  assertion failed: (area(&mesh) - 200.0).abs() < 1.0
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test graphics::path::tests::stroke_width_scales_with_dpi_and_supports_thin_lines ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact graphics::path_ref::tests::path_reference_matches_msaa4_and_aliased_goldens --nocapture`: **KILLED** (assertion at crates/macon-engine/src/graphics/golden_cpu.rs:145), exit 101, chạy 1 test: có, 0 s.

  ```
  thread 'graphics::path_ref::tests::path_reference_matches_msaa4_and_aliased_goldens' (825275) panicked at crates/macon-engine/src/graphics/golden_cpu.rs:145:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.10s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'graphics::path_ref::tests::path_reference_matches_msaa4_and_aliased_goldens' (825275) panicked at crates/macon-engine/src/graphics/golden_cpu.rs:145:5:
  path_msaa4_1_25x.png: 463 pixels differ by more than 1 (allowed 75), worst 216
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test graphics::path_ref::tests::path_reference_matches_msaa4_and_aliased_goldens ... FAILED
  ```

### PA-46: Đầu nét `Square` thành `Butt`

Vùng: nét: join, cap, miter, độ rộng.

Tệp `crates/macon-engine/src/graphics/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                    LineCap::Square => lyon::LineCap::Square,
+                    LineCap::Square => lyon::LineCap::Butt,
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact graphics::path::tests::stroke_line_area_depends_on_cap --nocapture`: **KILLED** (assertion at crates/macon-engine/src/graphics/path.rs:1868), exit 101, chạy 1 test: có, 19 s.

  ```
  thread 'graphics::path::tests::stroke_line_area_depends_on_cap' (825674) panicked at crates/macon-engine/src/graphics/path.rs:1868:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'graphics::path::tests::stroke_line_area_depends_on_cap' (825674) panicked at crates/macon-engine/src/graphics/path.rs:1868:9:
  1000
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test graphics::path::tests::stroke_line_area_depends_on_cap ... FAILED
  ```

### PA-47: Bỏ qua `miter_limit` nhỏ (lyon luôn nhận giới hạn ≥ 50)

Vùng: nét: join, cap, miter, độ rộng.

Tệp `crates/macon-engine/src/graphics/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                    .with_miter_limit(style.miter_limit);
+                    .with_miter_limit(style.miter_limit.max(50.0));
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact graphics::path::tests::miter_over_the_limit_becomes_a_bevel --nocapture`: **KILLED** (assertion at crates/macon-engine/src/graphics/path.rs:1902), exit 101, chạy 1 test: có, 19 s.

  ```
  thread 'graphics::path::tests::miter_over_the_limit_becomes_a_bevel' (825896) panicked at crates/macon-engine/src/graphics/path.rs:1902:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'graphics::path::tests::miter_over_the_limit_becomes_a_bevel' (825896) panicked at crates/macon-engine/src/graphics/path.rs:1902:9:
  assertion `left == right` failed
    left: [-0.98058057, -5.0, 150.49498, 24.902903]
   right: [-0.98058057, -5.0, 100.98058, 24.902903]
  ```

### PA-5: Khoá cache bỏ `scale`

Vùng: cache: trúng, thu hồi.

Tệp `crates/macon-engine/src/gpu/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            scale: scale.to_bits(),
-            tolerance: TOLERANCE_PX.to_bits(),
+            scale: scale.to_bits() & 0,
+            tolerance: TOLERANCE_PX.to_bits(),
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::path::tests::cache_key_separates_scale_and_style --nocapture`: **KILLED** (assertion at crates/macon-engine/src/gpu/path.rs:1227), exit 101, chạy 1 test: có, 19 s.

  ```
  thread 'gpu::path::tests::cache_key_separates_scale_and_style' (826178) panicked at crates/macon-engine/src/gpu/path.rs:1227:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::path::tests::cache_key_separates_scale_and_style' (826178) panicked at crates/macon-engine/src/gpu/path.rs:1227:9:
  assertion `left == right` failed
    left: 7
   right: 8
  ```

### PA-6: Khoá cache bỏ kiểu (tô, nét và mọi thông số nét chung một mục)

Vùng: cache: trúng, thu hồi.

Tệp `crates/macon-engine/src/gpu/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            style,
-            scale: scale.to_bits(),
+            style: style.map(|_| 0),
+            scale: scale.to_bits(),
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::path::tests::cache_key_separates_scale_and_style --nocapture`: **KILLED** (assertion at crates/macon-engine/src/gpu/path.rs:1227), exit 101, chạy 1 test: có, 18 s.

  ```
  thread 'gpu::path::tests::cache_key_separates_scale_and_style' (826441) panicked at crates/macon-engine/src/gpu/path.rs:1227:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::path::tests::cache_key_separates_scale_and_style' (826441) panicked at crates/macon-engine/src/gpu/path.rs:1227:9:
  assertion `left == right` failed
    left: 2
   right: 8
  ```

### PA-7: Bỏ thu hồi LRU (cache vượt trần)

Vùng: cache: trúng, thu hồi.

Tệp `crates/macon-engine/src/gpu/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    fn evict_to(&mut self, cap: u64) {
-        if self.bytes <= cap {
+    fn evict_to(&mut self, cap: u64) {
+        if true || self.bytes <= cap {
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::path::tests::cache_stays_within_cap_or_working_set --nocapture`: **KILLED** (assertion at crates/macon-engine/src/gpu/path.rs:2064), exit 101, chạy 1 test: có, 18 s.

  ```
  thread 'gpu::path::tests::cache_stays_within_cap_or_working_set' (826664) panicked at crates/macon-engine/src/gpu/path.rs:2064:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.02s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::path::tests::cache_stays_within_cap_or_working_set' (826664) panicked at crates/macon-engine/src/gpu/path.rs:2064:13:
  khung 7: 40176 > max(40000, 11264)
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::path::tests::cache_stays_within_cap_or_working_set ... FAILED
  ```

### PA-32: LRU thu hồi cả mục dùng ở khung này (bỏ ghim)

Vùng: cache: trúng, thu hồi.

Tệp `crates/macon-engine/src/gpu/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            .filter(|(_, entry)| entry.last_used != self.frame)
+            .filter(|_| true)
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::path::tests::an_oversized_mesh_does_not_starve_the_next_path --nocapture`: **KILLED** (assertion at crates/macon-engine/src/gpu/path.rs:2342), exit 101, chạy 1 test: có, 18 s.

  ```
  thread 'gpu::path::tests::an_oversized_mesh_does_not_starve_the_next_path' (826915) panicked at crates/macon-engine/src/gpu/path.rs:2342:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::path::tests::an_oversized_mesh_does_not_starve_the_next_path' (826915) panicked at crates/macon-engine/src/gpu/path.rs:2342:9:
  assertion `left == right` failed
    left: Some(5)
   right: Some(2)
  ```

### PA-29: Kết quả `Err` của tessellation không vào cache

Vùng: cache: trúng, thu hồi.

Tệp `crates/macon-engine/src/gpu/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                self.insert(key, Value::Failed(error.clone()), units, false);
+
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::path::tests::failed_tessellation_is_cached_and_not_rerun --nocapture`: **KILLED** (assertion at crates/macon-engine/src/gpu/path.rs:1709), exit 101, chạy 1 test: có, 19 s.

  ```
  thread 'gpu::path::tests::failed_tessellation_is_cached_and_not_rerun' (827134) panicked at crates/macon-engine/src/gpu/path.rs:1709:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.35s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::path::tests::failed_tessellation_is_cached_and_not_rerun' (827134) panicked at crates/macon-engine/src/gpu/path.rs:1709:9:
  assertion `left == right` failed
    left: (2, 0, 15657679)
   right: (0, 2, 0)
  ```

### PA-33: Khoá bằng địa chỉ dữ liệu (móc `cache_address`) thay `PathId`

Vùng: cache: trúng, thu hồi.

Tệp `crates/macon-engine/src/gpu/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            id: path.id(),
+            id: cache_address(path) as u64,
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::path::tests::a_new_path_never_hits_a_dead_paths_entry --nocapture`: **KILLED** (assertion at crates/macon-engine/src/gpu/path.rs:1265), exit 101, chạy 1 test: có, 19 s.

  ```
  thread 'gpu::path::tests::a_new_path_never_hits_a_dead_paths_entry' (827393) panicked at crates/macon-engine/src/gpu/path.rs:1265:31:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::path::tests::a_new_path_never_hits_a_dead_paths_entry' (827393) panicked at crates/macon-engine/src/gpu/path.rs:1265:31:
  assertion `left == right` failed
    left: [0.0, 0.0, 10.0, 10.0]
   right: [100.0, 100.0, 130.0, 130.0]
  ```

### PA-44: Mục lỗi và mục cỡ tính 0 byte vào cache

Vùng: cache: trúng, thu hồi.

Tệp `crates/macon-engine/src/gpu/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            Value::Failed(_) | Value::Size { .. } => PATH_ENTRY_BYTES,
+            Value::Failed(_) | Value::Size { .. } => 0,
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::path::tests::pinned_error_and_size_entries_are_charged --nocapture`: **KILLED** (assertion at crates/macon-engine/src/gpu/path.rs:1728), exit 101, chạy 1 test: có, 19 s.

  ```
  thread 'gpu::path::tests::pinned_error_and_size_entries_are_charged' (827657) panicked at crates/macon-engine/src/gpu/path.rs:1728:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::path::tests::pinned_error_and_size_entries_are_charged' (827657) panicked at crates/macon-engine/src/gpu/path.rs:1728:13:
  assertion `left == right` failed
    left: 0
   right: 25600
  ```

### PA-28: Bỏ ngân sách công cộng dồn của khung (mọi path trượt đều chạy)

Vùng: ngân sách, cull, bộ đếm bỏ.

Tệp `crates/macon-engine/src/gpu/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        self.meter = budget.map_or_else(WorkMeter::unlimited, WorkMeter::frame);
+        self.meter = budget.map_or_else(WorkMeter::unlimited, |_| WorkMeter::unlimited());
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::path::tests::frame_budget_defers_misses_and_counts_them --nocapture`: **KILLED** (assertion at crates/macon-engine/src/gpu/path.rs:2229), exit 101, chạy 1 test: có, 19 s.

  ```
  thread 'gpu::path::tests::frame_budget_defers_misses_and_counts_them' (827897) panicked at crates/macon-engine/src/gpu/path.rs:2229:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::path::tests::frame_budget_defers_misses_and_counts_them' (827897) panicked at crates/macon-engine/src/gpu/path.rs:2229:9:
  assertion `left == right` failed
    left: [Mesh, Mesh, Mesh]
   right: [Mesh, Deferred, Deferred]
  ```

### PA-35: Bỏ ngoại lệ `DEFER_MAX` (path bị hoãn lâu không được miễn)

Vùng: ngân sách, cull, bộ đếm bỏ.

Tệp `crates/macon-engine/src/gpu/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        !self.missed || self.starved == Some(*key)
+        !self.missed || (self.starved == Some(*key) && cfg!(any()))
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::path::tests::a_changing_list_does_not_starve_an_old_miss --nocapture`: **KILLED** (assertion at crates/macon-engine/src/gpu/path.rs:2405), exit 101, chạy 1 test: có, 18 s.

  ```
  thread 'gpu::path::tests::a_changing_list_does_not_starve_an_old_miss' (828155) panicked at crates/macon-engine/src/gpu/path.rs:2405:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::path::tests::a_changing_list_does_not_starve_an_old_miss' (828155) panicked at crates/macon-engine/src/gpu/path.rs:2405:9:
  assertion `left == right` failed
    left: None
   right: Some(5)
  ```

### PA-36: Bỏ van redraw (xin khung tiếp mãi khi còn path hoãn)

Vùng: ngân sách, cull, bộ đếm bỏ.

Tệp `crates/macon-engine/src/gpu/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        self.asked = deferred > 0 && self.asked_in_chain < self.chain_deferred;
+        self.asked = deferred > 0;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::path::tests::new_paths_every_frame_still_stop_the_valve --nocapture`: **KILLED** (assertion at crates/macon-engine/src/gpu/path.rs:2554), exit 101, chạy 1 test: có, 18 s.

  ```
  thread 'gpu::path::tests::new_paths_every_frame_still_stop_the_valve' (828400) panicked at crates/macon-engine/src/gpu/path.rs:2554:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.02s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::path::tests::new_paths_every_frame_still_stop_the_valve' (828400) panicked at crates/macon-engine/src/gpu/path.rs:2554:13:
  van không dừng
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::path::tests::new_paths_every_frame_still_stop_the_valve ... FAILED
  ```

### PA-17: Cull nét không nở theo độ rộng nét

Vùng: ngân sách, cull, bộ đếm bỏ.

Tệp `crates/macon-engine/src/gpu/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                    Ok(width) => {
-                        f64::from(width) / 2.0
-                            * f64::from(stroke.miter_limit).max(std::f64::consts::SQRT_2)
-                    }
+                    Ok(_) => 0.0,
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::path::tests::culled_path_is_never_tessellated --nocapture`: **KILLED** (assertion at crates/macon-engine/src/gpu/path.rs:1400), exit 101, chạy 1 test: có, 19 s.

  ```
  thread 'gpu::path::tests::culled_path_is_never_tessellated' (828640) panicked at crates/macon-engine/src/gpu/path.rs:1400:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::path::tests::culled_path_is_never_tessellated' (828640) panicked at crates/macon-engine/src/gpu/path.rs:1400:9:
  assertion `left == right` failed
    left: [Culled, Culled]
   right: [Culled, Mesh]
  ```

### PA-18: Không nâng tolerance cho path rất lớn

Vùng: ngân sách, cull, bộ đếm bỏ.

Tệp `crates/macon-engine/src/gpu/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        .max(relative)
+        .max(relative * 0.0)
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::path::tests::huge_path_gets_a_coarser_tolerance_not_an_error --nocapture`: **KILLED** (assertion at crates/macon-engine/src/gpu/path.rs:1342), exit 101, chạy 1 test: có, 19 s.

  ```
  thread 'gpu::path::tests::huge_path_gets_a_coarser_tolerance_not_an_error' (828865) panicked at crates/macon-engine/src/gpu/path.rs:1342:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::path::tests::huge_path_gets_a_coarser_tolerance_not_an_error' (828865) panicked at crates/macon-engine/src/gpu/path.rs:1342:9:
  0.05000000074505806
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::path::tests::huge_path_gets_a_coarser_tolerance_not_an_error ... FAILED
  ```

### PA-34: Đếm cặp không dừng theo ngân sách còn lại (chạy hết rồi mới tính công)

Vùng: ngân sách, cull, bộ đếm bỏ.

Tệp `crates/macon-engine/src/graphics/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        let affordable = meter.allowance() / weights::TEST;
+        let affordable = u64::MAX;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact graphics::path::tests::overlap_count_stops_at_the_remaining_budget --nocapture`: **KILLED** (assertion at crates/macon-engine/src/graphics/path.rs:2823), exit 101, chạy 1 test: có, 18 s.

  ```
  thread 'graphics::path::tests::overlap_count_stops_at_the_remaining_budget' (829107) panicked at crates/macon-engine/src/graphics/path.rs:2823:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'graphics::path::tests::overlap_count_stops_at_the_remaining_budget' (829107) panicked at crates/macon-engine/src/graphics/path.rs:2823:9:
  assertion `left == right` failed
    left: 0
   right: 5487
  ```

### PA-43: Bước 3 của ngân sách so cả `u` (công kiểm đã tiêu cộng `u_lyon`) thay vì chỉ `u_lyon`

Vùng: ngân sách, cull, bộ đếm bỏ.

Tệp `crates/macon-engine/src/graphics/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        meter.charge(lyon_units)?;
+        meter.charge(lyon_units.saturating_add(meter.path))?;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::path::tests::a_miss_is_deferred_only_for_the_work_left --nocapture`: **KILLED** (assertion at crates/macon-engine/src/gpu/path.rs:2290), exit 101, chạy 1 test: có, 19 s.

  ```
  thread 'gpu::path::tests::a_miss_is_deferred_only_for_the_work_left' (829388) panicked at crates/macon-engine/src/gpu/path.rs:2290:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::path::tests::a_miss_is_deferred_only_for_the_work_left' (829388) panicked at crates/macon-engine/src/gpu/path.rs:2290:9:
  assertion `left == right` failed
    left: [Mesh, Deferred]
   right: [Mesh, Mesh]
  ```

### PA-15: Path bỏ vì ngân sách không cộng `over_budget` (offscreen phải `Err`)

Vùng: ngân sách, cull, bộ đếm bỏ.

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                d.paths_dropped += 1;
-                d.over_budget += 1;
+                d.paths_dropped += 1;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact path_random::out_of_domain_paths_are_dropped_and_counted --nocapture`: **KILLED** (assertion at crates/macon-engine/tests/offscreen/path_random.rs:343), exit 101, chạy 1 test: có, 5 s.

  ```
  thread 'path_random::out_of_domain_paths_are_dropped_and_counted' (829511) panicked at crates/macon-engine/tests/offscreen/path_random.rs:343:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 56 filtered out; finished in 0.22s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'path_random::out_of_domain_paths_are_dropped_and_counted' (829511) panicked at crates/macon-engine/tests/offscreen/path_random.rs:343:21:
  seed 0x5eedb00700030015 ca 5 Off scale 1.5 Budget (star {175/87}): Ok(())
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test path_random::out_of_domain_paths_are_dropped_and_counted ... FAILED
  ```

### PA-16: `InvalidPath` cộng `over_budget`

Vùng: ngân sách, cull, bộ đếm bỏ.

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            Drawn::Failed(_) => d.paths_dropped += 1,
+            Drawn::Failed(_) => {
+                d.paths_dropped += 1;
+                d.over_budget += 1;
+            }
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact path_random::out_of_domain_paths_are_dropped_and_counted --nocapture`: **KILLED** (assertion at crates/macon-engine/tests/offscreen/path_random.rs:363), exit 101, chạy 1 test: có, 5 s.

  ```
  thread 'path_random::out_of_domain_paths_are_dropped_and_counted' (829690) panicked at crates/macon-engine/tests/offscreen/path_random.rs:363:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 56 filtered out; finished in 0.19s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'path_random::out_of_domain_paths_are_dropped_and_counted' (829690) panicked at crates/macon-engine/tests/offscreen/path_random.rs:363:21:
  assertion `left == right` failed: seed 0x5eedb00700030015 ca 0 Off scale 1.25 InvalidStroke (miter +inf: StrokeStyle { width: 2.0, join: Miter, cap: Butt, miter_limit: inf })
    left: [1, 1, 0, 0, 0]
   right: [1, 0, 0, 0, 0]
  ```

### PA-3: Bỏ `offset` khi ghi đỉnh

Vùng: offset, làm tròn 1/256, ghi đỉnh.

Tệp `crates/macon-engine/src/gpu/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        let x = f64::from(p[0]) + offset_px[0];
-        let y = f64::from(p[1]) + offset_px[1];
+        let x = f64::from(p[0]) + offset_px[0] * 0.0;
+        let y = f64::from(p[1]) + offset_px[1] * 0.0;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::path::tests::vertices_carry_the_offset_and_rebased_indices --nocapture`: **KILLED** (assertion at crates/macon-engine/src/gpu/path.rs:1653), exit 101, chạy 1 test: có, 19 s.

  ```
  thread 'gpu::path::tests::vertices_carry_the_offset_and_rebased_indices' (830007) panicked at crates/macon-engine/src/gpu/path.rs:1653:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::path::tests::vertices_carry_the_offset_and_rebased_indices' (830007) panicked at crates/macon-engine/src/gpu/path.rs:1653:13:
  assertion `left == right` failed: đỉnh 0
    left: -1.0
   right: -0.89
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::path_tests::offset_moves_the_mesh_not_the_cache --nocapture`: **KILLED** (assertion at crates/macon-engine/src/offscreen/path_tests.rs:142), exit 101, chạy 1 test: có, 0 s.

  ```
  thread 'offscreen::path_tests::offset_moves_the_mesh_not_the_cache' (830020) panicked at crates/macon-engine/src/offscreen/path_tests.rs:142:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.16s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::path_tests::offset_moves_the_mesh_not_the_cache' (830020) panicked at crates/macon-engine/src/offscreen/path_tests.rs:142:5:
  offset Point { x: 7.25, y: 3.5 }: 401 pixel lệch, đầu: [(12, 4, [242, 140, 26, 255], [26, 26, 26, 255]), (13, 4, [242, 140, 26, 255], [26, 26, 26, 255]), (14, 4, [242, 140, 26, 255], [26, 26, 26, 255]), (11, 5, [242, 140, 26, 255], [26, 26, 26, 255]), (12, 5, [242, 140, 26, 255], [26, 26, 26, 255]), (13, 5, [242, 140, 26, 255], [26, 26, 26, 255]), (14, 5, [242, 140, 26, 255], [26, 26, 26, 255]), (15, 5, [242, 140, 26, 255], [26, 26, 26, 255])]
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::path_tests::offset_moves_the_mesh_not_the_cache ... FAILED
  ```

### PA-4: Cộng `offset` hai lần khi ghi đỉnh

Vùng: offset, làm tròn 1/256, ghi đỉnh.

Tệp `crates/macon-engine/src/gpu/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        let x = f64::from(p[0]) + offset_px[0];
-        let y = f64::from(p[1]) + offset_px[1];
+        let x = f64::from(p[0]) + offset_px[0] * 2.0;
+        let y = f64::from(p[1]) + offset_px[1] * 2.0;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::path::tests::vertices_carry_the_offset_and_rebased_indices --nocapture`: **KILLED** (assertion at crates/macon-engine/src/gpu/path.rs:1653), exit 101, chạy 1 test: có, 19 s.

  ```
  thread 'gpu::path::tests::vertices_carry_the_offset_and_rebased_indices' (830346) panicked at crates/macon-engine/src/gpu/path.rs:1653:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::path::tests::vertices_carry_the_offset_and_rebased_indices' (830346) panicked at crates/macon-engine/src/gpu/path.rs:1653:13:
  assertion `left == right` failed: đỉnh 0
    left: -0.78
   right: -0.89
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::path_tests::offset_moves_the_mesh_not_the_cache --nocapture`: **KILLED** (assertion at crates/macon-engine/src/offscreen/path_tests.rs:142), exit 101, chạy 1 test: có, 0 s.

  ```
  thread 'offscreen::path_tests::offset_moves_the_mesh_not_the_cache' (830359) panicked at crates/macon-engine/src/offscreen/path_tests.rs:142:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.14s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::path_tests::offset_moves_the_mesh_not_the_cache' (830359) panicked at crates/macon-engine/src/offscreen/path_tests.rs:142:5:
  offset Point { x: 7.25, y: 3.5 }: 409 pixel lệch, đầu: [(21, 8, [25, 25, 25, 255], [242, 140, 26, 255]), (20, 9, [25, 25, 25, 255], [242, 140, 26, 255]), (21, 9, [25, 25, 25, 255], [242, 140, 26, 255]), (22, 9, [25, 25, 25, 255], [242, 140, 26, 255]), (23, 9, [25, 25, 25, 255], [242, 140, 26, 255]), (24, 9, [25, 25, 25, 255], [242, 140, 26, 255]), (25, 9, [25, 25, 25, 255], [242, 140, 26, 255]), (19, 10, [25, 25, 25, 255], [242, 140, 26, 255])]
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::path_tests::offset_moves_the_mesh_not_the_cache ... FAILED
  ```

### PA-48: Dịch pixel của `offset` không làm tròn về lưới 1/256 px

Vùng: offset, làm tròn 1/256, ghi đỉnh.

Tệp `crates/macon-engine/src/graphics/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-.map(|v| (f64::from(v) * scale * OFFSET_STEPS_PER_PX).round() / OFFSET_STEPS_PER_PX)
+.map(|v| (f64::from(v) * scale * OFFSET_STEPS_PER_PX) / OFFSET_STEPS_PER_PX)
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact graphics::path_ref::tests::fill_overlaps_at_odd_offsets_are_the_recorded_ones --nocapture`: **KILLED** (assertion at crates/macon-engine/src/graphics/path_ref.rs:2665), exit 101, chạy 1 test: có, 42 s.

  ```
  thread 'graphics::path_ref::tests::fill_overlaps_at_odd_offsets_are_the_recorded_ones' (831895) panicked at crates/macon-engine/src/graphics/path_ref.rs:2665:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 22.58s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'graphics::path_ref::tests::fill_overlaps_at_odd_offsets_are_the_recorded_ones' (831895) panicked at crates/macon-engine/src/graphics/path_ref.rs:2665:9:
  assertion `left == right` failed: (ca, dịch, mẫu bội > 1 [X4, Off]) khác tập đã biết
    left: [(537, 1, [1, 0]), (962, 2, [1, 0]), (1100, 2, [1, 0]), (1653, 2, [1, 0]), (1880, 2, [1, 0]), (1964, 1, [1, 0])]
   right: [(272, 2, [1, 0]), (614, 3, [1, 0]), (1623, 1, [0, 1])]
  ```

### PA-25: NDC không lật trục y

Vùng: offset, làm tròn 1/256, ghi đỉnh.

Tệp `crates/macon-engine/src/gpu/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        let ndc_y = (1.0 - y / height * 2.0) as f32;
+        let ndc_y = (y / height * 2.0 - 1.0) as f32;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::path_tests::path_cells_match_the_aliased_reference --nocapture`: **KILLED** (assertion at crates/macon-engine/src/offscreen/path_tests.rs:142), exit 101, chạy 1 test: có, 22 s.

  ```
  thread 'offscreen::path_tests::path_cells_match_the_aliased_reference' (833496) panicked at crates/macon-engine/src/offscreen/path_tests.rs:142:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.19s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::path_tests::path_cells_match_the_aliased_reference' (833496) panicked at crates/macon-engine/src/offscreen/path_tests.rs:142:5:
  1x: 2422 pixel lệch, đầu: [(22, 2, [242, 140, 26, 255], [26, 26, 26, 255]), (22, 3, [242, 140, 26, 255], [26, 26, 26, 255]), (22, 4, [242, 140, 26, 255], [26, 26, 26, 255]), (21, 5, [242, 140, 26, 255], [26, 26, 26, 255]), (22, 5, [242, 140, 26, 255], [26, 26, 26, 255]), (19, 6, [25, 25, 25, 255], [242, 140, 26, 255]), (20, 6, [25, 25, 25, 255], [242, 140, 26, 255]), (21, 6, [242, 140, 26, 255], [26, 26, 26, 255])]
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::path_tests::path_cells_match_the_aliased_reference ... FAILED
  ```

### PA-8: Không cộng gốc chỉ số của path thứ hai trong lớp

Vùng: offset, làm tròn 1/256, ghi đỉnh.

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            base as u32,
+            0,
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::path_tests::two_paths_share_one_draw_and_keep_colours --nocapture`: **KILLED** (assertion at crates/macon-engine/src/offscreen/path_tests.rs:508), exit 101, chạy 1 test: có, 22 s.

  ```
  thread 'offscreen::path_tests::two_paths_share_one_draw_and_keep_colours' (834130) panicked at crates/macon-engine/src/offscreen/path_tests.rs:508:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.15s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::path_tests::two_paths_share_one_draw_and_keep_colours' (834130) panicked at crates/macon-engine/src/offscreen/path_tests.rs:508:5:
  assertion `left == right` failed
    left: [255, 0, 0, 255]
   right: [0, 0, 255, 255]
  ```

### PA-9: Chỉ số bản ghi của đỉnh lệch một bản ghi (path dùng màu của path sau)

Vùng: offset, làm tròn 1/256, ghi đỉnh.

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            record,
-            base as u32,
+            record + 8,
+            base as u32,
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::path_tests::two_paths_share_one_draw_and_keep_colours --nocapture`: **KILLED** (assertion at crates/macon-engine/src/offscreen/path_tests.rs:507), exit 101, chạy 1 test: có, 22 s.

  ```
  thread 'offscreen::path_tests::two_paths_share_one_draw_and_keep_colours' (834602) panicked at crates/macon-engine/src/offscreen/path_tests.rs:507:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.18s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::path_tests::two_paths_share_one_draw_and_keep_colours' (834602) panicked at crates/macon-engine/src/offscreen/path_tests.rs:507:5:
  assertion `left == right` failed
    left: [0, 0, 255, 255]
   right: [255, 0, 0, 255]
  ```

### PA-23: Gradient không dịch theo `offset`

Vùng: gradient trên path, màu bản ghi.

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            Some(paint) => encode_translated(paint, build.scale, path.offset),
+            Some(paint) => {
+                encode_translated(paint, build.scale, crate::geometry::Point::new(0.0, 0.0))
+            }
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::path_paint_tests::gradient_follows_the_offset --nocapture`: **KILLED** (assertion at crates/macon-engine/src/offscreen/path_tests.rs:142), exit 101, chạy 1 test: có, 22 s.

  ```
  thread 'offscreen::path_paint_tests::gradient_follows_the_offset' (835072) panicked at crates/macon-engine/src/offscreen/path_tests.rs:142:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.22s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::path_paint_tests::gradient_follows_the_offset' (835072) panicked at crates/macon-engine/src/offscreen/path_tests.rs:142:5:
  offset Point { x: 13.25, y: 6.5 }: 630 pixel lệch, đầu: [(41, 13, [26, 51, 255, 255], [215, 215, 114, 255]), (42, 13, [26, 51, 255, 255], [209, 210, 129, 255]), (43, 13, [26, 51, 255, 255], [203, 204, 141, 255]), (35, 14, [26, 51, 255, 255], [236, 205, 47, 255]), (36, 14, [26, 51, 255, 255], [233, 214, 48, 255]), (37, 14, [26, 51, 255, 255], [231, 222, 50, 255]), (38, 14, [26, 51, 255, 255], [229, 229, 54, 255]), (39, 14, [26, 51, 255, 255], [224, 224, 83, 255])]
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::path_paint_tests::gradient_follows_the_offset ... FAILED
  ```

### PA-24: Gradient lùi vẽ trong suốt thay `color`

Vùng: gradient trên path, màu bản ghi.

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                self.paint.record_fallback(reason);
-                build.paint.push_record(premultiplied, None)
+                self.paint.record_fallback(reason);
+                build.paint.push_record([0.0; 4], None)
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::path_paint_tests::path_gradient_falls_back_to_colour --nocapture`: **KILLED** (assertion at crates/macon-engine/src/offscreen/path_paint_tests.rs:281), exit 101, chạy 1 test: có, 23 s.

  ```
  thread 'offscreen::path_paint_tests::path_gradient_falls_back_to_colour' (835622) panicked at crates/macon-engine/src/offscreen/path_paint_tests.rs:281:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.35s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::path_paint_tests::path_gradient_falls_back_to_colour' (835622) panicked at crates/macon-engine/src/offscreen/path_paint_tests.rs:281:5:
  assertion `left == right` failed: trần stop: path tô bằng `color`
    left: [128, 127, 128, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25
   right: [128, 127, 128, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25
  ```

### PA-26: Kiểm chỗ bản ghi đòi 31 B thay 32 B

Vùng: gradient trên path, màu bản ghi.

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if build.paint.len().saturating_add(RECORD_BYTES) > self.paint.byte_cap() {
+        if build.paint.len().saturating_add(RECORD_BYTES - 1) > self.paint.byte_cap() {
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::path_paint_tests::paint_buffer_with_31_bytes_left_drops_the_path --nocapture`: **KILLED** (assertion at crates/macon-engine/src/offscreen/path_paint_tests.rs:539), exit 101, chạy 1 test: có, 22 s.

  ```
  thread 'offscreen::path_paint_tests::paint_buffer_with_31_bytes_left_drops_the_path' (836114) panicked at crates/macon-engine/src/offscreen/path_paint_tests.rs:539:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.19s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::path_paint_tests::paint_buffer_with_31_bytes_left_drops_the_path' (836114) panicked at crates/macon-engine/src/offscreen/path_paint_tests.rs:539:9:
  assertion `left == right` failed: màu đặc
    left: [25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 2
   right: [25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 255, 25, 25, 25, 2
  ```

### PA-10: Màu bản ghi không nhân alpha

Vùng: gradient trên path, màu bản ghi.

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        let premultiplied = [r * a, g * a, b * a, a];
+        let premultiplied = [r, g, b, a];
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::path_tests::many_faint_layers_stay_in_the_blend_interval --nocapture`: **KILLED** (assertion at crates/macon-engine/src/offscreen/path_tests.rs:142), exit 101, chạy 1 test: có, 23 s.

  ```
  thread 'offscreen::path_tests::many_faint_layers_stay_in_the_blend_interval' (836560) panicked at crates/macon-engine/src/offscreen/path_tests.rs:142:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.58s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::path_tests::many_faint_layers_stay_in_the_blend_interval' (836560) panicked at crates/macon-engine/src/offscreen/path_tests.rs:142:5:
  400 lớp mờ: 576 pixel lệch, đầu: [(4, 4, [255, 255, 255, 255], [187, 89, 26, 255]), (5, 4, [255, 255, 255, 255], [187, 89, 26, 255]), (6, 4, [255, 255, 255, 255], [187, 89, 26, 255]), (7, 4, [255, 255, 255, 255], [187, 89, 26, 255]), (8, 4, [255, 255, 255, 255], [187, 89, 26, 255]), (9, 4, [255, 255, 255, 255], [187, 89, 26, 255]), (10, 4, [255, 255, 255, 255], [187, 89, 26, 255]), (11, 4, [255, 255, 255, 255], [187, 89, 26, 255])]
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::path_tests::many_faint_layers_stay_in_the_blend_interval ... FAILED
  ```

### PA-21: `Auto` bỏ qua cờ có path (mọi pass 4 mẫu)

Vùng: MSAA X4/Auto, đường P/F của R.

Tệp `crates/macon-engine/src/gpu/samples.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        Msaa::Auto if !has_path => 1,
+        Msaa::Auto if !has_path && cfg!(any()) => 1,
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::path_msaa_tests::auto_gives_attachments_only_to_path_layers --nocapture`: **KILLED** (assertion at crates/macon-engine/src/offscreen/path_msaa_tests.rs:843), exit 101, chạy 1 test: có, 22 s.

  ```
  thread 'offscreen::path_msaa_tests::auto_gives_attachments_only_to_path_layers' (837075) panicked at crates/macon-engine/src/offscreen/path_msaa_tests.rs:843:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.35s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::path_msaa_tests::auto_gives_attachments_only_to_path_layers' (837075) panicked at crates/macon-engine/src/offscreen/path_msaa_tests.rs:843:9:
  assertion `left == right` failed: khung 0, path trong A false, ở lớp chính false: số mẫu từng pass
    left: [4, 4, 4, 4]
   right: [1, 1, 1, 1]
  ```

### PA-22: `Auto` không đặt cờ (pass có path vẽ 1 mẫu)

Vùng: MSAA X4/Auto, đường P/F của R.

Tệp `crates/macon-engine/src/gpu/samples.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        Msaa::Auto if !has_path => 1,
+        Msaa::Auto => 1,
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::path_msaa_tests::path_cells_match_the_msaa4_reference --nocapture`: **KILLED** (assertion at crates/macon-engine/src/offscreen/path_msaa_tests.rs:204), exit 101, chạy 1 test: có, 24 s.

  ```
  MEASURED path-msaa-positions msaa=X4 adapter="llvmpipe (LLVM 15.0.7, 256 bits)" positions=[(6, 2), (14, 6), (2, 10), (10, 14)] unit=1/16 standard=yes
  MEASURED path-msaa-positions msaa=Auto adapter="llvmpipe (LLVM 15.0.7, 256 bits)" positions=[(6, 2), (14, 6), (2, 10), (10, 14)] unit=1/16 standard=yes
  thread 'offscreen::path_msaa_tests::path_cells_match_the_msaa4_reference' (838473) panicked at crates/macon-engine/src/offscreen/path_msaa_tests.rs:204:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 1.85s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::path_msaa_tests::path_cells_match_the_msaa4_reference' (838473) panicked at crates/macon-engine/src/offscreen/path_msaa_tests.rs:204:13:
  assertion `left == right` failed: Auto 1x: pass có path vẽ 4 mẫu
    left: [1]
   right: [4]
  ```

### PA-42: Bộ chọn đường nhận "có pass 4 mẫu" thay số mẫu của pass gốc

Vùng: MSAA X4/Auto, đường P/F của R.

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        (attachments, pass_samples(msaa, choice, root_path))
+        (attachments, pass_samples(msaa, choice, true))
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::path_msaa_tests::auto_gives_attachments_only_to_path_layers --nocapture`: **KILLED** (assertion at crates/macon-engine/src/offscreen/path_msaa_tests.rs:855), exit 101, chạy 1 test: có, 21 s.

  ```
  thread 'offscreen::path_msaa_tests::auto_gives_attachments_only_to_path_layers' (839859) panicked at crates/macon-engine/src/offscreen/path_msaa_tests.rs:855:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.49s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::path_msaa_tests::auto_gives_attachments_only_to_path_layers' (839859) panicked at crates/macon-engine/src/offscreen/path_msaa_tests.rs:855:9:
  assertion `left == right` failed: khung 1, path trong A true, ở lớp chính false: đường của R
    left: Some(RetainedFull)
   right: Some(RetainedPartial)
  ```

### PA-49: Pass gốc 4 mẫu được đi đường P của `R`

Vùng: MSAA X4/Auto, đường P/F của R.

Tệp `crates/macon-engine/src/gpu/retained/policy.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if input.samples > 1 || !input.caps.partial {
+        if !input.caps.partial {
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::retained::tests::root_samples_decide_the_retained_path --nocapture`: **KILLED** (assertion at crates/macon-engine/src/gpu/retained/tests.rs:960), exit 101, chạy 1 test: có, 19 s.

  ```
  thread 'gpu::retained::tests::root_samples_decide_the_retained_path' (840556) panicked at crates/macon-engine/src/gpu/retained/tests.rs:960:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::retained::tests::root_samples_decide_the_retained_path' (840556) panicked at crates/macon-engine/src/gpu/retained/tests.rs:960:13:
  assertion `left == right` failed: X4, path Root, nhánh Keep, R vẽ ở 4 mẫu
    left: RetainedPartial
   right: RetainedFull
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::retained::tests::selector_branches --nocapture`: **KILLED** (assertion at crates/macon-engine/src/gpu/retained/tests.rs:773), exit 101, chạy 1 test: có, 0 s.

  ```
  thread 'gpu::retained::tests::selector_branches' (840569) panicked at crates/macon-engine/src/gpu/retained/tests.rs:773:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::retained::tests::selector_branches' (840569) panicked at crates/macon-engine/src/gpu/retained/tests.rs:773:9:
  assertion `left == right` failed
    left: Decision { path: RetainedPartial, reason: None, copy: true }
   right: Decision { path: RetainedFull, reason: None, copy: true }
  ```

### PA-19: Biên damage là hộp điểm điều khiển, không nở theo nét

Vùng: damage, bộ đếm so nội dung.

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        let [x0, y0, x1, y1] = cached.bounds();
+        let [x0, y0, x1, y1] = path.path.control_bounds().map(|v| v * build.scale);
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::path_tests::changed_path_in_segment_damages_only_its_bounds --nocapture`: **KILLED** (assertion at crates/macon-engine/src/offscreen/path_tests.rs:1170), exit 101, chạy 1 test: có, 19 s.

  ```
  thread 'offscreen::path_tests::changed_path_in_segment_damages_only_its_bounds' (841057) panicked at crates/macon-engine/src/offscreen/path_tests.rs:1170:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.19s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::path_tests::changed_path_in_segment_damages_only_its_bounds' (841057) panicked at crates/macon-engine/src/offscreen/path_tests.rs:1170:5:
  assertion `left == right` failed: damage trước gộp phải đúng bằng hộp lưới cũ và mới của path
    left: [PixelBox { x0: 11, y0: 11, x1: 49, y1: 31 }, PixelBox { x0: 18, y0: 20, x1: 72, y1: 44 }]
   right: [PixelBox { x0: 7, y0: 7, x1: 53, y1: 38 }, PixelBox { x0: 15, y0: 13, x1: 76, y1: 51 }]
  ```

### PA-20: `Path::eq` trả `true` khi khác `PathId` mà không so nội dung

Vùng: damage, bộ đếm so nội dung.

Tệp `crates/macon-engine/src/graphics/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        self.data.segments == other.data.segments
+        let _ = &other.data.segments;
+        true
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::path_tests::path_geometry_alone_damages_old_and_new_mesh_bounds --nocapture`: **KILLED** (assertion at crates/macon-engine/src/offscreen/path_tests.rs:1215), exit 101, chạy 1 test: có, 18 s.

  ```
  thread 'offscreen::path_tests::path_geometry_alone_damages_old_and_new_mesh_bounds' (841337) panicked at crates/macon-engine/src/offscreen/path_tests.rs:1215:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.14s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::path_tests::path_geometry_alone_damages_old_and_new_mesh_bounds' (841337) panicked at crates/macon-engine/src/offscreen/path_tests.rs:1215:5:
  assertion `left == right` failed: chỉ đổi hình: damage trước gộp phải đúng bằng hộp lưới cũ và mới của path
    left: []
   right: [PixelBox { x0: 12, y0: 11, x1: 58, y1: 42 }, PixelBox { x0: 15, y0: 13, x1: 76, y1: 51 }]
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact graphics::path::tests::equality_uses_the_id_first_then_the_content --nocapture`: **KILLED** (assertion at crates/macon-engine/src/graphics/path.rs:2761), exit 101, chạy 1 test: có, 0 s.

  ```
  thread 'graphics::path::tests::equality_uses_the_id_first_then_the_content' (841409) panicked at crates/macon-engine/src/graphics/path.rs:2761:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'graphics::path::tests::equality_uses_the_id_first_then_the_content' (841409) panicked at crates/macon-engine/src/graphics/path.rs:2761:9:
  assertion `left != right` failed
    left: Path { data: PathData { id: 1, bounds: [0.0, 0.0, 100.0, 100.0], segments: [MoveTo(Point { x: 0.0, y: 0.0 }), LineTo(Point { x: 100.0, y: 0.0 }), LineTo(Point { x: 100.0, y: 100.0 }), LineTo(Point { x: 0.0, y: 100.0 }), Close] } }
   right: Path { data: PathData { id: 3, bounds: [0.0, 0.0, 99.0, 99.0], segments: [MoveTo(Point { x: 0.0, y: 0.0 }), LineTo(Point { x: 99.0, y: 0.0 }), LineTo(Point { x: 99.0, y: 99.0 }), LineTo(Point { x: 0.0, y: 99.0 }), Close] } }
  ```

### PA-50: `Path::eq` bỏ lối tắt cùng `PathId` (so nội dung cả path giữ nguyên)

Vùng: damage, bộ đếm so nội dung.

Tệp `crates/macon-engine/src/graphics/path.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if self.data.id == other.data.id {
+        if self.data.id == other.data.id && cfg!(any()) {
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::path_tests::unchanged_path_arc_skips_content_compare --nocapture`: **KILLED** (assertion at crates/macon-engine/src/offscreen/path_tests.rs:1263), exit 101, chạy 1 test: có, 18 s.

  ```
  thread 'offscreen::path_tests::unchanged_path_arc_skips_content_compare' (841670) panicked at crates/macon-engine/src/offscreen/path_tests.rs:1263:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.14s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::path_tests::unchanged_path_arc_skips_content_compare' (841670) panicked at crates/macon-engine/src/offscreen/path_tests.rs:1263:9:
  assertion `left == right` failed: khung 1: path giữ nguyên bị so nội dung
    left: 2
   right: 0
  ```

### PA-30: Path đã vẽ báo damage `None` (`record_leaf` không có biên)

Vùng: damage, bộ đếm so nội dung.

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        self.record_leaf(build, || quad.and_then(|q| quad_box(q, clip.pixel_box())));
+        self.record_leaf(build, || {
+            quad.and_then(|q| quad_box(q, clip.pixel_box()))
+                .filter(|_| false)
+        });
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::path_tests::path_geometry_alone_damages_old_and_new_mesh_bounds --nocapture`: **KILLED** (assertion at crates/macon-engine/src/offscreen/path_tests.rs:1215), exit 101, chạy 1 test: có, 18 s.

  ```
  thread 'offscreen::path_tests::path_geometry_alone_damages_old_and_new_mesh_bounds' (841975) panicked at crates/macon-engine/src/offscreen/path_tests.rs:1215:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.14s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::path_tests::path_geometry_alone_damages_old_and_new_mesh_bounds' (841975) panicked at crates/macon-engine/src/offscreen/path_tests.rs:1215:5:
  assertion `left == right` failed: chỉ đổi hình: damage trước gộp phải đúng bằng hộp lưới cũ và mới của path
    left: []
   right: [PixelBox { x0: 12, y0: 11, x1: 58, y1: 42 }, PixelBox { x0: 15, y0: 13, x1: 76, y1: 51 }]
  ```

### PA-12: Lượt `Path` không đặt scissor của clip (scissor cả đích)

Vùng: scissor, clip.

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        build.plan.push(BatchKind::Path, indices as u32, clip);
+        build.plan.push(BatchKind::Path, indices as u32, PixelRect::full(build.physical));
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::path_msaa_tests::path_clips_at_one_sample --nocapture`: **KILLED** (assertion at crates/macon-engine/src/offscreen/path_msaa_tests.rs:452), exit 101, chạy 1 test: có, 19 s.

  ```
  thread 'offscreen::path_msaa_tests::path_clips_at_one_sample' (842276) panicked at crates/macon-engine/src/offscreen/path_msaa_tests.rs:452:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.19s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::path_msaa_tests::path_clips_at_one_sample' (842276) panicked at crates/macon-engine/src/offscreen/path_msaa_tests.rs:452:13:
  [Rect { origin: Point { x: 10.4, y: 10.5 }, size: Size { width: 40.0, height: 30.0 } }] scale 1: 14160 pixel sai, đầu: [(0, 0, [255, 255, 255, 255]), (1, 0, [255, 255, 255, 255]), (2, 0, [255, 255, 255, 255]), (3, 0, [255, 255, 255, 255]), (4, 0, [255, 255, 255, 255]), (5, 0, [255, 255, 255, 255]), (6, 0, [255, 255, 255, 255]), (7, 0, [255, 255, 255, 255])]
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::path_msaa_tests::path_clips_at_one_sample ... FAILED
  ```

### PA-13: Gộp lượt `Path` qua chỗ đổi clip (lượt sau dùng scissor của lượt trước)

Vùng: scissor, clip.

Tệp `crates/macon-engine/src/gpu/batch.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                if last.kind == kind && last.scissor == scissor && kind != BatchKind::Viewport =>
+                if last.kind == kind
+                    && (last.scissor == scissor || kind == BatchKind::Path)
+                    && kind != BatchKind::Viewport =>
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::path_msaa_tests::path_clips_at_one_sample --nocapture`: **KILLED** (assertion at crates/macon-engine/src/offscreen/path_msaa_tests.rs:452), exit 101, chạy 1 test: có, 19 s.

  ```
  thread 'offscreen::path_msaa_tests::path_clips_at_one_sample' (842598) panicked at crates/macon-engine/src/offscreen/path_msaa_tests.rs:452:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.15s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::path_msaa_tests::path_clips_at_one_sample' (842598) panicked at crates/macon-engine/src/offscreen/path_msaa_tests.rs:452:13:
  [Rect { origin: Point { x: 0.0, y: 0.0 }, size: Size { width: 24.0, height: 24.0 } }, Rect { origin: Point { x: 120.0, y: 64.0 }, size: Size { width: 40.0, height: 32.0 } }] scale 1: 1280 pixel sai, đầu: [(120, 64, [0, 0, 0, 255]), (121, 64, [0, 0, 0, 255]), (122, 64, [0, 0, 0, 255]), (123, 64, [0, 0, 0, 255]), (124, 64, [0, 0, 0, 255]), (125, 64, [0, 0, 0, 255]), (126, 64, [0, 0, 0, 255]), (127, 64, [0, 0, 0, 255])]
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::path_msaa_tests::path_clips_at_one_sample ... FAILED
  ```

### PA-40: Tham chiếu lưu alpha bằng mã sRGB

Vùng: gradient trên path, màu bản ghi.

Tệp `crates/macon-engine/src/graphics/path_ref.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    let alpha = 255.0 * (src[3] + keep * f64::from(dst[3]) / 255.0);
+    let alpha = encode(src[3] + keep * f64::from(dst[3]) / 255.0);
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact graphics::path_ref::tests::alpha_channel_is_stored_linear --nocapture`: **KILLED** (assertion at crates/macon-engine/src/graphics/path_ref.rs:2091), exit 101, chạy 1 test: có, 18 s.

  ```
  thread 'graphics::path_ref::tests::alpha_channel_is_stored_linear' (842879) panicked at crates/macon-engine/src/graphics/path_ref.rs:2091:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'graphics::path_ref::tests::alpha_channel_is_stored_linear' (842879) panicked at crates/macon-engine/src/graphics/path_ref.rs:2091:9:
  assertion `left == right` failed
    left: [137, 137, 137, 137]
   right: [137, 137, 137, 64]
  ```

### PA-51: Cận dưới của khoảng trộn không dời ngưỡng `ε_q` (`Round::Lo` làm tròn gần nhất)

Vùng: gradient trên path, màu bản ghi.

Tệp `crates/macon-engine/src/graphics/path_ref.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        Round::Lo => (x - 0.5 - eps).ceil(),
+        Round::Lo => (x - 0.5).ceil(),
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact graphics::path_ref::tests::blend_interval_contains_every_rounding --nocapture`: **KILLED** (assertion at crates/macon-engine/src/graphics/path_ref.rs:2005), exit 101, chạy 1 test: có, 18 s.

  ```
  thread 'graphics::path_ref::tests::blend_interval_contains_every_rounding' (843135) panicked at crates/macon-engine/src/graphics/path_ref.rs:2005:33:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1235 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'graphics::path_ref::tests::blend_interval_contains_every_rounding' (843135) panicked at crates/macon-engine/src/graphics/path_ref.rs:2005:33:
  mực 0 nền 15 α 0.019607844 lần 1 kênh 0: [15, 15, 15, 255] ≤ [14, 14, 14, 255] ≤ [15, 15, 15, 255]
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test graphics::path_ref::tests::blend_interval_contains_every_rounding ... FAILED
  ```

Dòng kết luận của lượt: `KIT_STATUS=0`.
