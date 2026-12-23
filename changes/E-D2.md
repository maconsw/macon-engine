# E-D2: gộp vùng damage (CPU, chỉ báo)

ADR 0017 QĐ-8 "Gộp vùng (E-D2)", QĐ-9 (định nghĩa `a`), mục 7.5 hàng E-D2. Sau E-D1. Gộp danh sách hình
chữ nhật hỏng (pixel vật lý, đã là cũ ∪ mới) thành nhiều nhất K hình. CHỈ phía CPU: cách vẽ không đổi,
mọi khung vẫn vẽ toàn bộ; ảnh, golden, headless không đổi. K, ngưỡng và trần đầu vào chọn từ bench
CPU. **K = 8 và trần 32 vùng ĐÃ CHỐT** (chủ dự án, 2026-12-20, issue #111; ADR 0017 QĐ-8); chỉ ngưỡng gộp
25 % còn tạm, E-D4 chốt bằng benchmark RTX 5060.

## 1. Thay đổi

- Công khai (cộng thêm; `FrameStats` đã `#[non_exhaustive]`):
  - `FrameStats::damage_rects` nay là số hình SAU gộp (trước: số hình chưa gộp, có thể chồng nhau).
  - `FrameStats::damage_px` giữ nguyên nghĩa: diện tích hợp THẬT của các vùng hỏng trước gộp.
  - Mới `FrameStats::damage_px_merged: u64`: diện tích hợp các hình sau gộp, luôn `>= damage_px`; toàn
    khung bằng rộng × cao; mức `Off` hoặc lần thử không vẽ: 0.
- Nội bộ: module mới `damage::merge` (`merge_regions`, `merge_capped`, `MergeConfig { max_rects,
  waste_pct }`, `MergeConfig::DEFAULT` = K 8, ngưỡng 25 %, `N_MAX_REGIONS` = 32);
  `Damage::{rects (đã gộp), px (trước gộp), px_merged}`; `DamageTracker::merge` (cấu hình, mặc định
  `DEFAULT`; chỉ test đổi); `FrameWork::add_damage` nhận thêm `px_merged`.
- Tài liệu: `docs/SDK.md` (mục Damage), `docs/RELEASE_NOTES.md` (Chưa phát hành), rustdoc của
  `FrameStats`, `DisplayList`, `//!` của `damage`; `docs/CODEMAP.md` sinh lại.

### Đường vào (khai báo đủ, bài học E-D1 (d))

| Đường vào | Ai gọi | Bất biến giữ ở đâu |
|---|---|---|
| `merge::merge_regions(rects, frame, config)` | chỉ `Diff::into_damage` (damage từng phần) | chính hàm (ĐIỂM DUY NHẤT gộp) |
| `merge::merge_capped(.., cap)` | `merge_regions` (cap = `N_MAX_REGIONS`) và bench (cap lớn) | như trên; trần là tham số |
| `Damage::full` | `finish` khi toàn khung | không gộp: đúng một hình = cả đích (hoặc rỗng nếu cỡ 0), `px_merged = px` |
| `DamageTracker::merge` (trường `pub(crate)`) | test đổi K/ngưỡng | `max_rects = 0` coi như 1, `waste_pct > 100` coi như 100 |
| `FrameWork::add_damage(full, rects, px, px_merged, dup)` | `gpu/draw.rs` (cửa sổ, headless, offscreen) | chép số của `Damage`; toàn khung thắng khi vẽ lại như E-D1 |

## 2. Quyết định

- **Hợp đồng** (`damage/merge.rs`, đầu module): bao phủ (mọi pixel đầu vào trong khung nằm trong đầu ra;
  bất biến cứng), số hình `<= max(K, 1)`, mỗi hình không rỗng, trong khung, là hình bao của một nhóm hình
  đầu vào; kẹp hình vào khung, bỏ hình rỗng/âm; tất định theo TẬP đầu vào (khử trùng TRƯỚC mọi phép
  đếm, kể cả phép so trần, rồi sắp theo thứ tự toàn phần trước khi gộp; hoà khoá theo chỉ số trong dãy
  đã sắp; không bảng băm); đầu ra đã sắp.
- **Phần thừa** của cặp = `diện_tích(hình_bao) − diện_tích(a ∪ b)`, mỗi nhóm coi là hình bao đặc của nó.
  Vì vậy ngưỡng là ngưỡng của MỖI BƯỚC gộp, không phải trần phần thừa tổng: khoảng trống đã lấp ở bước
  trước được tính như pixel của nhóm, nên gộp dây chuyền có thể vượt ngưỡng. Ví dụ (test bảng "pha ngưỡng:
  gộp dây chuyền", ngưỡng 5 %): ba ô 10x10 xếp dọc cách nhau 1 px, `[0, 10)`, `[11, 21)`, `[22, 32)`
  theo `y`. Bước 1 gộp hai ô đầu: hình bao 10x21 = 210, hợp 200, thừa 10 (4,8 % <= 5 %). Bước 2 gộp nhóm
  (coi là cả 210 pixel) với ô thứ ba: hình bao 10x32 = 320, hợp 210 + 100 = 310, thừa 10 (3,1 % <= 5 %).
  Kết quả là một hình 320 pixel cho 300 pixel hỏng: thừa thật 20 = 6,25 % hình bao, vượt ngưỡng 5 % dù
  từng bước đều đạt. Bench "vài vùng gần": ngưỡng 25 % ra 1 hình thừa 30,7 %.
- **Hai pha.** (1) Ngưỡng: lặp gộp cặp có TỶ LỆ thừa (`thừa / hình_bao`) nhỏ nhất khi
  `thừa × 100 <= ngưỡng × hình_bao`. Theo tỷ lệ vì theo số tuyệt đối thì cặp nhỏ (thừa ít pixel nhưng tỷ
  lệ cao) chặn cặp lớn (thừa nhiều pixel nhưng tỷ lệ thấp) (test bảng "theo tỷ lệ, không theo số tuyệt
  đối"). (2) K: còn hơn K nhóm thì gộp cặp có phần thừa TUYỆT ĐỐI nhỏ nhất (thêm ít pixel vẽ nhất).
- **`<=` thay vì "nhỏ hơn"** (lệch câu chữ của ADR/brief, có chủ đích): với `<`, ngưỡng 0 % không gộp cả
  hình chứa nhau hay hai hình ghép khít thành một hình (thừa 0). Với `<=`, ngưỡng 0 % gộp đúng các cặp
  không thừa. Test bảng "ngưỡng đúng bằng tỷ lệ thừa: gộp" (20 % với ngưỡng 20) và "ngưỡng dưới tỷ lệ
  thừa: giữ" (ngưỡng 19) chốt biên này. PM có thể đổi lại `<` nếu muốn đúng câu chữ.
- **Trần đầu vào `N_MAX_REGIONS` = 32** (đếm hình hợp lệ KHÁC NHAU sau kẹp; bản lặp không đếm): nhiều
  hơn thì kết quả là MỘT hình bao của mọi hình đầu vào. Khử trùng làm TRƯỚC khi so trần trong cùng lượt
  kẹp: so tuyến tính với các hình khác nhau đã gom, dừng gom ở hình khác nhau thứ 33, nên O(n × 32) phép
  so khi đầu vào lặp nhiều, O(n + 32²) khi các hình đều khác nhau, một cấp phát cỡ 32 (dùng lại làm đầu
  ra khi vượt trần). Bản r0 đếm hình TRƯỚC khử trùng: 32 hình rời cộng một bản lặp thành 33 và ra một
  hình bao, trái hợp đồng "chỉ phụ thuộc tập hình" (review r1, mục 7). Chọn hình bao, KHÔNG chọn vẽ
  toàn khung: bảng "Vẽ toàn khung khi" của QĐ-8 không có điều kiện "nhiều vùng", thêm một `FullReason` là
  đổi hợp đồng QĐ-8; hình bao là kết quả của chính phép gộp với K = 1 nên giữ mọi bất biến; hình bao lớn sẽ
  bị `a >= T_partial` (QĐ-9.2, E-D4) đưa về vẽ toàn khung. `full_redraw` vì vậy không đổi nghĩa.
- **Độ phức tạp.** Mỗi nhóm `i` nhớ cặp tốt nhất với các nhóm `j > i`; gộp `(i, j)` chỉ tính lại dòng của
  nhóm mới, khoá mới `(r, i)` của mọi dòng trước, và dòng đang trỏ tới nhóm vừa đổi/chết mà khoá mới lớn
  hơn khoá cũ (khoá cũ là cận dưới của dòng). Thường O(n²), xấu nhất O(n³); với n <= 32 khối lượng bị
  chặn theo cấu trúc bởi `n² + (n − 1)(n² + 2n)` lần tính khoá (test `merge_work_is_bounded_by_the_input_cap`
  đếm tất định, không theo đồng hồ: tối đa 2 206 lần ở n = 32 trên 500 đầu vào ngẫu nhiên × 3 cấu hình;
  trần cấu trúc 34 752). Không có đệ quy.
- **Không dùng trần 64.** Bench (mục 4, bảng 2): phép gộp tham lam ở n = 64 tốn 77–168 µs p50 (đầu vào
  ngẫu nhiên tốn nhất trong 300: 152–168 µs), vượt ngân sách 0,1 ms cho <= 64 vùng; n = 48 tốn 94–109 µs.
  n = 32: 27–30 µs (tốn nhất), nên trần 32 giữ ngân sách với biên khoảng 3 lần trên máy ồn. 33–64 vùng đi
  đường hình bao (< 1,1 µs; sau r1 < 1,8 µs, mục 7).
- **`damage_px` giữ diện tích trước gộp** (theo brief); `damage_px_merged` mới cho diện tích sau gộp.
  **Lưu ý cho E-D4 / PM:** QĐ-9 định nghĩa `a = damage_px / (rộng × cao)` "tính sau khi gộp vùng (E-D2)".
  Theo nghĩa đó `a` phải dùng `damage_px_merged` (phần thật sự sẽ vẽ), không phải `damage_px` như tên
  trường gợi ý. Chưa sửa ADR (ngoài phạm vi); E-D4 cần chọn và ghi rõ. **Đã chốt** (chủ dự án,
  2026-12-17, nhắc lại 2026-12-20, issue #111): `a` dùng `damage_px_merged`; ADR 0017 QĐ-9 ghi
  `a = damage_px_merged / (rộng × cao vật lý)`.
- **Mặc định K = 8 (đã chốt 2026-12-20), ngưỡng 25 % (còn tạm, chờ E-D4)** (số trong `MergeConfig::DEFAULT`):
  - K: từ 8 lên 16 chỉ giảm thừa vừa phải ở hình dạng rải (đường chéo 45 → 30 %, hai cụm (ngưỡng 0–10 %)
    25 → 16,7 %, 24 hàng chữ 80 → 40 %) mà gấp đôi số vùng tối đa (mỗi vùng là một vùng scissor/pass của
    đường vẽ một phần); xuống 4 thì thừa tăng rõ (đường chéo 52,5 %, hai cụm 45,8 %, 24 hàng 100 %).
  - Ngưỡng: 0–5 % giữ riêng cả các vùng sát nhau (6 nút cách 8 px: 6 hình); 10 % gom chúng thành 2 hình
    (thừa 8,9 %) nhưng hai cụm nhỏ vẫn bị pha K ép thành 8 hình; 25 % gom theo cụm (6 nút: 1 hình thừa 30,7
    %; hai cụm: 2 hình thừa 56,2 %, phần thừa tuyệt đối nhỏ vì vùng nhỏ) mà chưa gộp các vùng xa (24 hàng
    chữ cách 24 px vẫn 8 hình); 50 % bắt đầu gộp vùng xa (24 hàng: 1 hình thừa 115 %).
  - Phương án thay thế nếu bench GPU cho thấy chi phí mỗi vùng thấp: K = 8, ngưỡng 10 %.

## 3. Bảng test → yêu cầu

Test ở `src/damage/merge/tests.rs` (trừ khi ghi khác). Chạy `cargo test -p macon-engine --lib -- merge`.

| Yêu cầu | Test |
|---|---|
| Bảng ví dụ cố định (21 dòng): rỗng, một hình, tràn khung (kẹp), ngoài khung/chạm biên (bỏ), rỗng/âm (bỏ), ghép khít và chứa nhau ở 0 %, trùng lặp, hai hình xa (giữ / K = 1 hình bao), K = 0 như 1, biên ngưỡng `<=` (20 % / 19 %), ngưỡng > 100 %, pha K chọn thừa TUYỆT ĐỐI nhỏ nhất dù tỷ lệ cao hơn (K = 3, ngưỡng 0 %: cặp nhỏ thừa 1 px, tỷ lệ 1/3, thắng cặp lớn thừa 60 px, tỷ lệ 60/3 660), gộp dây chuyền, pha ngưỡng theo tỷ lệ, khung lệch gốc, đúng trần (gộp thường), trên trần (hình bao), đúng trần + bản lặp (như đúng trần); mỗi dòng chạy cả với đầu vào đảo thứ tự | `merge_table_matches_expected_regions` |
| 32 hình rời + một bản lặp ở mọi vị trí (đếm thô 33) ⇒ giống hệt 32 hình (K 1 000, ngưỡng 0 %); thêm một hình KHÁC ⇒ hình bao | `duplicates_do_not_push_the_input_over_the_cap` |
| Đột biến "pha K chọn theo tỷ lệ" (`MergeCountByRatio`) làm bảng đỏ ở dòng pha K (dòng pha K cũ của r0, một cặp có cả thừa tuyệt đối lẫn tỷ lệ nhỏ nhất, không bắt được) | `table_catches_count_phase_by_ratio` |
| Mô hình tham chiếu ngẫu nhiên ĐỘC LẬP (bitmap trên lưới 6–25 × 4–19, 4 000 hạt; K ∈ {0,1,2,3,4,8,16,1000}, ngưỡng ∈ {0,5,10,25,50,100,150}; 0–40 hình hoặc 32–95 hình, có tràn khung, rỗng, âm; 10 % ca SÁT TRẦN: 31, 32 hoặc 33 hình khác nhau trong khung + 1–3 bản lặp + 0–2 hình ngẫu nhiên): số hình <= max(K,1); hình không rỗng, trong khung; đầu ra đã sắp, không lặp; BAO PHỦ pixel; đầu vào rỗng ⇒ đầu ra rỗng; mỗi hình chứa pixel đầu vào và nằm trong hình bao pixel đầu vào; hoán vị + bản lặp + rác (rỗng, âm, ngoài khung) ⇒ cùng đầu ra (không còn ngoại lệ "bản lặp đẩy qua trần"); đầu ra = kết quả trên TẬP hình khác nhau sau kẹp (kẹp bằng tay); hơn 32 hình KHÁC NHAU ⇒ đúng hình bao; đầu ra < K hình ⇒ mọi cặp có tỷ lệ thừa (đếm pixel) TRÊN ngưỡng; ngưỡng 0 % ⇒ hợp đầu ra = hợp đầu vào. Độ phủ nhánh (đòi > 0): kẹp 2 992, rỗng/âm 2 222, vượt trần 318, đúng trần hoặc trần + 1 hình khác nhau 280, bản lặp đẩy số thô qua trần còn số khác nhau thì không 200, pha K chạy 1 114, pha K không chạy 1 978, có gộp 2 475 | `random_regions_match_the_bitmap_reference_model` |
| Khối lượng việc tất định: vượt trần không tính khoá nào (10 000 hình: 0 lần); ở trần dưới trần cấu trúc | `merge_work_is_bounded_by_the_input_cap` |
| Tích hợp damage: 12 segment rời cùng đổi ⇒ 12 hình trước gộp, `px` = 12 × 196, `rects` <= K, `px_merged >= px`; K = 1 / ngưỡng 100 % ⇒ đúng hình bao; K = 4, ngưỡng 0 % ⇒ 4 hình tính TAY trong test (hàng 0, hàng 1, ba ô đầu hàng 2, ô cuối hàng 2; r0 chép kỳ vọng từ chính kết quả); ngưỡng 0 %, K = 16 ⇒ không gộp | `damage_rects_are_merged_but_px_stays_the_true_union` (`gpu/damage_tests.rs`) |
| Oracle damage của E-D1 nay kiểm thêm: mọi pixel trước gộp nằm trong hình đã gộp, `px` = số pixel hợp trước gộp (đếm từng pixel), `px_merged` = số pixel hợp sau gộp, hình không rỗng, trong đích; mô hình ngẫu nhiên E-D1 (1 440 khung) kiểm thêm `rects` <= K | `damage_mask`/`check`, `random_scenes_damage_covers_every_changed_cell` (`gpu/damage_tests.rs`) |
| `FrameStats` báo đúng số sau gộp và cả hai diện tích (GPU, lavapipe) | `offscreen_damage_covers_changed_pixels` (`offscreen.rs`) |

Mô hình ngẫu nhiên E-D1 sau gộp: `damage_px` cộng mọi khung GIỐNG HỆT E-D1 (15 219 955), 1 062 khung diff
có 606 hình trước gộp → 495 hình sau gộp.

**Đột biến** (hook `cfg(test)` theo luồng, `damage::Mutation::Merge*`, đọc một lần mỗi lời gọi), mỗi cái
làm mô hình ngẫu nhiên đỏ (`random_regions_catch_every_merge_mutation`), trừ `MergeCountByRatio` do bảng
bắt (`table_catches_count_phase_by_ratio`). Lỗi đầu tiên theo mô hình r1 (thêm ca sát trần nên hạt khác
r0):

| Đột biến | Lỗi đầu tiên |
|---|---|
| Bỏ cột pixel biên của hình đầu ra đầu tiên (`MergeDropsEdge`) | hạt 0: pixel (12, 1) của đầu vào nằm ngoài đầu ra; cả mô hình damage E-D1 (`random_scenes_catch_every_mutation`): hạt 0 bước 0, pixel (135, 30) hỏng trước gộp nằm ngoài hình đã gộp |
| Bỏ pha K (`MergeIgnoresK`) | hạt 1: 16 hình, quá K = 1 |
| Không sắp đầu vào: phụ thuộc thứ tự (`MergeKeepsInputOrder`) | hạt 7: hoán vị + bản lặp + rác cho kết quả khác |
| Không kẹp vào khung (`MergeNoClamp`) | hạt 0: hình (-4, -4, 21, 26) ra ngoài khung |
| Không bỏ hình rỗng/âm (`MergeKeepsInvalid`) | hạt 2: hình (0, 3, 21, 19) ra ngoài hình bao đầu vào |
| Đảo dấu so ngưỡng (`MergeThresholdInverted`) | hạt 3: cặp thừa 3/12 đạt ngưỡng mà không gộp |
| So trần với số hình TRƯỚC khử trùng (`MergeCountsDuplicates`, lỗi của r0) | hạt 7: 35 hình hợp lệ, 32 hình khác nhau: đầu vào cho 1 hình bao, tập hình cho 4 hình |
| Pha K chọn theo tỷ lệ (`MergeCountByRatio`) | bảng, dòng "pha K: cặp thừa tuyệt đối nhỏ nhất, không theo tỷ lệ" |

## 4. Đo

`merge_bench` (`#[ignore]`), home1 (Linux, Xeon E5-2660 v4 2,0 GHz, 28 luồng, máy DÙNG CHUNG),
`cargo test --release -p macon-engine --lib --locked merge_bench -- --ignored --nocapture`. Khung
1920x1080. Mỗi ô: 201 mẫu sau 10 mẫu khởi động, một mẫu là trung bình của `max(1, 4096 / n)` lời gọi
liền nhau; đo cả kẹp, sắp, cấp phát đầu ra. Bản test (có hook đột biến, đọc một lần mỗi lời gọi). Thời
gian trên home1 dao động tới 2–2,5 lần giữa các phiên (cùng mã: 1 hình 0,15–0,33 µs; 10 000 hình
121–162 µs), nên ghi khoảng của các lần chạy.

**Bảng 1** (lần chạy 09:07–09:10 UTC, load average 4,5 → 2,8): phần thừa `(hợp đầu ra − hợp đầu vào) /
hợp đầu vào` % / số hình đầu ra. Hình dạng: một vùng 200x100; 6 nút 60x20 cách 8 px; lưới 100x100 ô 8x4
(10 000, vượt trần); lưới 8x8 và 8x4 ô 10x10 rải cả khung (64 vượt trần, 32 ở trần); đường chéo 32 ô 20x20;
hai cụm 4x4 ô 12x12 ở hai góc; một hình lớn chứa 63 (vượt trần) hoặc 31 hình nhỏ; 48 hàng chữ cao 20 cách
2 px (vượt trần) và 24 hàng cách 24 px.

| Hình dạng | K | ngưỡng 0 % | 5 % | 10 % | 25 % | 50 % |
|---|---:|---|---|---|---|---|
| một vùng | 1–16 | 0,0 / 1 | 0,0 / 1 | 0,0 / 1 | 0,0 / 1 | 0,0 / 1 |
| vài vùng gần (6) | 1 | 30,7 / 1 | 30,7 / 1 | 30,7 / 1 | 30,7 / 1 | 30,7 / 1 |
| vài vùng gần (6) | 2 | 8,9 / 2 | 8,9 / 2 | 8,9 / 2 | 30,7 / 1 | 30,7 / 1 |
| vài vùng gần (6) | 4 | 4,4 / 4 | 4,4 / 4 | 8,9 / 2 | 30,7 / 1 | 30,7 / 1 |
| vài vùng gần (6) | 8, 16 | 0,0 / 6 | 0,0 / 6 | 8,9 / 2 | 30,7 / 1 | 30,7 / 1 |
| lưới 100x100 rải (10 000) | 1–16 | 486,8 / 1 | 486,8 / 1 | 486,8 / 1 | 486,8 / 1 | 486,8 / 1 |
| lưới 8x8 rải (64) | 1–16 | 25 118 / 1 | 25 118 / 1 | 25 118 / 1 | 25 118 / 1 | 25 118 / 1 |
| lưới 8x4 rải (32) | 1 | 43 206 / 1 | như 0 % | như 0 % | như 0 % | như 0 % |
| lưới 8x4 rải (32) | 2 | 29 475 / 2 | như 0 % | như 0 % | như 0 % | như 0 % |
| lưới 8x4 rải (32) | 4 | 2 012,5 / 4 | như 0 % | như 0 % | như 0 % | như 0 % |
| lưới 8x4 rải (32) | 8 | 1 725 / 8 | như 0 % | như 0 % | như 0 % | như 0 % |
| lưới 8x4 rải (32) | 16 | 1 150 / 16 | như 0 % | như 0 % | như 0 % | như 0 % |
| đường chéo (32) | 1 | 58,1 / 1 | 58,1 / 1 | 58,1 / 1 | 58,1 / 1 | 58,1 / 1 |
| đường chéo (32) | 2 | 56,2 / 2 | 56,2 / 2 | 56,2 / 2 | 58,1 / 1 | 58,1 / 1 |
| đường chéo (32) | 4 | 52,5 / 4 | 52,5 / 4 | 52,5 / 4 | 58,1 / 1 | 58,1 / 1 |
| đường chéo (32) | 8 | 45,0 / 8 | 45,0 / 8 | 45,0 / 8 | 58,1 / 1 | 58,1 / 1 |
| đường chéo (32) | 16 | 30,0 / 16 | 30,0 / 16 | 30,0 / 16 | 58,1 / 1 | 58,1 / 1 |
| hai cụm xa (2x16) | 1 | 38 212 / 1 | 38 212 / 1 | 38 212 / 1 | 38 212 / 1 | 38 212 / 1 |
| hai cụm xa (2x16) | 2 | 56,2 / 2 | 56,2 / 2 | 56,2 / 2 | 56,2 / 2 | 56,2 / 2 |
| hai cụm xa (2x16) | 4 | 45,8 / 4 | 45,8 / 4 | 45,8 / 4 | 56,2 / 2 | 56,2 / 2 |
| hai cụm xa (2x16) | 8 | 25,0 / 8 | 25,0 / 8 | 25,0 / 8 | 56,2 / 2 | 56,2 / 2 |
| hai cụm xa (2x16) | 16 | 16,7 / 16 | 16,7 / 16 | 16,7 / 16 | 56,2 / 2 | 56,2 / 2 |
| hình lớn chứa 63 / 31 hình nhỏ | 1–16 | 0,0 / 1 | 0,0 / 1 | 0,0 / 1 | 0,0 / 1 | 0,0 / 1 |
| hàng chữ terminal (48) | 1–16 | 9,8 / 1 | 9,8 / 1 | 9,8 / 1 | 9,8 / 1 | 9,8 / 1 |
| hàng chữ terminal (24) | 1 | 115,0 / 1 | 115,0 / 1 | 115,0 / 1 | 115,0 / 1 | 115,0 / 1 |
| hàng chữ terminal (24) | 2 | 110,0 / 2 | 110,0 / 2 | 110,0 / 2 | 110,0 / 2 | 115,0 / 1 |
| hàng chữ terminal (24) | 4 | 100,0 / 4 | 100,0 / 4 | 100,0 / 4 | 100,0 / 4 | 115,0 / 1 |
| hàng chữ terminal (24) | 8 | 80,0 / 8 | 80,0 / 8 | 80,0 / 8 | 80,0 / 8 | 115,0 / 1 |
| hàng chữ terminal (24) | 16 | 40,0 / 16 | 40,0 / 16 | 40,0 / 16 | 40,0 / 16 | 115,0 / 1 |

Thời gian CPU một lần gộp (µs), hai lần chạy cùng mã cuối: A 08:55–08:59 (load 8,8 → 15,1), B 09:07–09:10
(load 4,5 → 2,8). Cột "25 cấu hình": min–max của p50 trên K × ngưỡng.

| Hình dạng | p50 (25 cấu hình) A / B | p95 tối đa A / B | K = 8, 25 %: p50 A / B |
|---|---:|---:|---:|
| một vùng | 0,15–0,33 / 0,15–0,17 | 0,41 / 0,22 | 0,33 / 0,16 |
| vài vùng gần (6) | 0,90–3,03 / 0,67–1,11 | 3,05 / 1,39 | 1,22 / 0,91 |
| lưới 100x100 rải (10 000) | 161,5–162,1 / 120,9–121,9 | 201,5 / 160,2 | 161,8 / 120,9 |
| lưới 8x8 rải (64, vượt trần) | 1,08–1,09 / 0,81 | 1,41 / 1,14 | 1,08 / 0,81 |
| lưới 8x4 rải (32) | 23,8–46,6 / 17,7–20,4 | 49,9 / 24,7 | 26,0 / 19,3 |
| đường chéo (32) | 19,1–47,5 / 14,2–19,2 | 48,9 / 22,6 | 19,2 / 14,3 |
| hai cụm xa (2x16) | 20,0–34,7 / 14,8–21,0 | 52,0 / 27,2 | 23,8 / 14,8 |
| hình lớn chứa 63 (vượt trần) | 1,09–1,40 / 0,81–0,86 | 1,52 / 0,96 | 1,35 / 0,81 |
| hình lớn chứa 31 (32) | 20,9–39,7 / 15,6 | 40,4 / 19,5 | 20,9 / 15,6 |
| hàng chữ terminal (48, vượt trần) | 0,82–1,13 / 0,61–0,62 | 1,14 / 0,82 | 0,82 / 0,62 |
| hàng chữ terminal (24) | 9,4–14,7 / 8,2–10,9 | 27,5 / 13,6 | 11,5 / 10,3 |

**Bảng 2: chi phí phép gộp tham lam theo n khi BỎ trần** (`merge_capped`, K 8, ngưỡng 25 %): đầu vào
ngẫu nhiên tốn việc nhất (theo số lần tính khoá) trong 300 đầu vào mỗi n, và n hình đầu của lưới 100x100.
µs p50 lần A / lần B; số lần tính khoá là tất định.

| n | ngẫu nhiên tốn nhất: lần tính khoá | p50 A / B | lưới: lần tính khoá | p50 A / B |
|---:|---:|---:|---:|---:|
| 8 | 67 | 1,66 / 1,46 | 28 | 0,96 / 0,87 |
| 16 | 470 | 7,42 / 6,31 | 324 | 5,74 / 4,98 |
| 24 | 1 094 | 17,1 / 14,9 | 784 | 13,1 / 11,2 |
| 32 | 1 996 | 30,1 / 26,6 | 1 436 | 22,3 / 19,9 |
| 48 | 6 849 | 108,7 / 93,6 | 3 316 | 49,9 / 44,0 |
| 64 | 11 105 | 168,5 / 151,5 | 5 964 | 86,4 / 77,2 |
| 128 | 66 694 | 1 160 / 904 | 26 792 | 438 / 437 |

- **Ngân sách <= 0,1 ms p50 cho <= 64 vùng: ĐẠT** nhờ trần 32: tới 32 vùng tối đa 47,5 µs p50 (lần A, máy
  ồn; lần B 21 µs), 33–64 vùng < 1,1 µs (hình bao). KHÔNG đạt nếu trần là 64 (77–168 µs): vì vậy chọn 32.
- **Ngân sách <= 0,3 ms p50 cho 10 000 vùng nhỏ không chồng: ĐẠT**, 121–162 µs p50 (p95 tối đa 0,20 ms)
  ở hai lần chạy mã cuối; một lần chạy với mã trước tối ưu cuối (cùng đường hình bao) ra 66 µs ở phiên ít
  tải hơn: dao động do máy, không do mã. Phần lớn là kẹp từng hình (khoảng 12–16 ns mỗi hình ở bản test).
- Tối ưu đã làm trong vòng này (đo trước/sau ở trên cùng phiên không có; số trước là lần chạy 08:40,
  load 5,8 → 12,1): ban đầu trần 64 với `u128` cho mọi phép tính và đọc hook đột biến trong vòng lặp:
  lưới 8x8 rải (64) 83–114 µs p50, hình lớn chứa 63: 78–95 µs. Bản cuối: diện tích nhóm tính sẵn, khoá
  `u64` (chỉ so tỷ lệ dùng `u128`), hook đọc một lần mỗi lời gọi, và trần 32.

**Damage cả khung (A/B với `main`).** `damage_bench` của E-D1 (không đổi), hai tệp chạy riêng (md5 khác
nhau: `main` 4254b50 và nhánh này), cùng phiên 09:16 (load 10,8 → 7,6), xen kẽ base, ed2 × 5 lần,
10 000 segment, ms:

| Khung | `finish` p50 base (min–max, trung vị) | `finish` p50 E-D2 | Chênh lệch theo cặp |
|---|---:|---:|---:|
| không đổi | 0,0003–0,0006 | 0,0004–0,0012 | +0,0001 (trung vị) |
| đổi 1 | 0,0012–0,0027 (0,0015) | 0,0019–0,0040 (0,0019) | +0,0002 … +0,0013 |
| đổi 10% | 0,3095–0,4136 (0,3107) | 0,3273–0,4363 (0,3501) | +0,018 … +0,078 (trung vị +0,025) |

"Đổi 10%" có khoảng 1 000 hình trước gộp (> trần) nên đi đường hình bao; phần thêm là một lượt kẹp và
cấp phát đầu ra. Cột "phần damage nóng" của bench nhiễu hơn (cột "chỉ duyệt", không liên quan mã này, lệch
tới 0,25 ms giữa các lần chạy). Mục tiêu 0,2 ms của E-D1 (10 000 segment không đổi): base 0,098–0,124,
E-D2 0,088–0,120 ms p50 nóng: vẫn đạt.

## 5. Chưa kiểm / giới hạn

- Số mặc định (K 8, ngưỡng 25 %, trần 32) chọn theo bench CPU và hình dạng tổng hợp (K và trần đã chốt
  2026-12-20 trên cơ sở đó; ngưỡng còn tạm, issue #111); chi phí mỗi
  vùng và mỗi pixel trên GPU chưa đo (E-D4). Chưa có hình dạng lấy từ app thật (Settings, terminal 12 000 ô
  của R0).
- Đầu vào vượt trần gộp thẳng về MỘT hình bao: hai cụm xa nhau với hơn 32 vùng sẽ ra hình bao gần cả
  khung. Nếu E-D4 thấy cần, phương án rẻ là gộp thô theo lưới ô (O(n), giữ bao phủ và tất định) trước khi
  gộp tham lam; chưa làm vì brief chỉ định hình bao hoặc toàn khung.
- Ngưỡng tính trên nhóm coi như hình đặc (mục 2), nên phần thừa tổng có thể vượt ngưỡng sau gộp dây
  chuyền.
- Phép tính khoá bão hoà ở `u64`: với khung cỡ gần `u32 × u32` có thể chọn cặp không tối ưu (không ảnh
  hưởng bao phủ hay số hình). Khung thật (<= 16 384²) không chạm.
- Thời gian đo trên bản test (có hook đột biến, đọc một lần mỗi lời gọi), chưa đo trên bản phát hành;
  home1 dùng chung, dao động 2–2,5 lần giữa các phiên. Chưa đo trên RTX 5060 / Windows.
- Nghĩa của `a` ở QĐ-9: đã chốt dùng `damage_px_merged` (chủ dự án, issue #111; mục 2).
- Ngoài phạm vi: không đổi đường vẽ (E-D3/E-D4), không có cờ công khai đổi K/ngưỡng.

## 6. Đã chạy

Vòng r1 (sau review r1, HEAD mã `5472b51`; các commit sau chỉ đổi tài liệu):

- home1, gate của brief, KHÔNG lọc (mã thoát là của chính chuỗi lệnh): `cargo fmt --check && cargo
  clippy --workspace --all-targets --locked -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc
  --workspace --no-deps --locked && MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --skip
  fixed_scene_stats_are_pinned && python3 tools/check_boundaries.py`: `REMOTE_EXIT=0`; lib 563 qua, 6 bỏ
  qua (`#[ignore]`); 37 dòng `test result: ok`; log không có `FAILED`, `panicked`, `SKIPPED` (đếm SAU khi
  chạy, trên log đã lưu); ranh giới OK.
- **Ngoại lệ `fixed_scene_stats_are_pinned`**, cùng home1 (Linux 5.15.0-204, cargo 1.100.1, adapter
  llvmpipe LLVM 15.0.7), hai lần chạy liền nhau, lệnh duy nhất là `MACON_REQUIRE_GPU=1 cargo test -p
  macon-engine --locked --test resource_snapshot` (không `grep`, không `;`):
  - `origin/main` `4254b50` (worktree tạm tách tại `origin/main`, đã xoá): `fixed_scene_stats_are_pinned`
    FAILED tại `tests/resource_snapshot.rs:88` (`glyph_cache_entries`: 9, kỳ vọng 10), 2 test còn lại
    qua; cargo thoát 101 (`REMOTE_EXIT=101`).
  - HEAD `5472b51`: giống hệt (cùng dòng 88, 9 ≠ 10, 2 qua 1 đỏ), cargo thoát 101.
  - Vậy lỗi có sẵn trên `main`, không do E-D2. Nguyên nhân font hệ thống là suy luận từ chính test (cảnh
    dùng `TextSystem::new()`, font của máy; chú thích ở `resource_snapshot.rs:105` nói test ghim số glyph
    theo font của máy CI), chưa xác minh bằng cách đổi font.
  - Cập nhật: issue #113 đã xác minh bằng cách đổi font (DejaVu Sans ra 9, Be Vietnam Pro ra 10) và sửa
    test sang font nhúng; gate không còn `--skip`. Xem `changes/ISSUE-113.md`.
- Bản r0 dưới đây ghi `REMOTE_EXIT=0` cho lệnh gate của PM có `grep`: đó là mã thoát của `grep`, không
  phải của `cargo test`. Không dùng con số đó làm bằng chứng.
- Cục bộ: `python tools/generate_codemap.py` rồi `--check` (khớp), `python tools/check_user_docs.py` (OK),
  `cargo fmt --all`.
- Đỏ trước khi sửa (home1, `cargo test -p macon-engine --lib --locked -- merge`, `REMOTE_EXIT=101`): 4 đỏ:
  bảng (dòng "đúng N_MAX hình khác nhau + bản lặp" ra một hình bao `(0, 0, 46, 4)`),
  `duplicates_do_not_push_the_input_over_the_cap`, mô hình ngẫu nhiên (hạt 7: 35 hình hợp lệ, 32 khác
  nhau, ra hình bao thay vì 4 hình), `table_catches_count_phase_by_ratio` (khi chưa có hook đột biến). Ca
  tích hợp K = 4 với kỳ vọng tính tay qua ngay (kỳ vọng đúng). Sau khi sửa: 11 qua, `REMOTE_EXIT=0`.

Vòng r0:

- home1, gate của brief (không lọc bằng `grep`): `cargo fmt --check && cargo clippy --workspace
  --all-targets --locked -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
  --locked && MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --skip fixed_scene_stats_are_pinned
  && python3 tools/check_boundaries.py`: xanh (`GATE_EXIT=0`); lib 561 qua, 6 bỏ qua (`#[ignore]`); 37 dòng
  `test result: ok`, không `FAILED`, `panicked`, `SKIPPED`; gồm test `offscreen_*` trên lavapipe; ranh giới
  OK.
- home1, lệnh gate của PM (quy tắc 4, có `--skip offscreen_` và `grep`): mọi `test result: ok` trừ
  `fixed_scene_stats_are_pinned` (`tests/resource_snapshot.rs:88`, `glyph_cache_entries` 9 thay vì 10):
  lỗi sẵn trên Linux đã ghi ở E-D1 mục 7 (font hệ thống), không liên quan damage; chạy riêng sau gate vẫn
  9 ≠ 10. Lưu ý: lệnh này lọc qua `grep` nên in `REMOTE_EXIT=0` dù có test đỏ.
- Cục bộ: `python tools/generate_codemap.py` rồi `--check` (khớp), `python tools/check_user_docs.py` (OK),
  `cargo fmt --all`.
- Bench: `merge_bench` ba lần (08:40 mã đầu, 08:55 và 09:07 mã cuối), `damage_bench` A/B với `main` (mục 4).

## 7. Sửa sau review r1

- **Trần đếm tập hình** (`damage/merge.rs`): khử trùng trước khi so trần (mục 2). `Diff::into_damage` vốn
  đã sắp và khử trùng trước khi gọi (`damage.rs`), nên damage thật không đổi; lỗi chỉ ở hợp đồng của hàm
  gộp. Đột biến mới `MergeCountsDuplicates` giữ lỗi cũ.
- **Test pha K** (`merge/tests.rs`, `gpu/damage_tests.rs`): dòng pha K dùng hai cặp có thứ tự theo thừa
  tuyệt đối và theo tỷ lệ NGƯỢC nhau; đột biến `MergeCountByRatio`; ca tích hợp K = 4 so với 4 hình tính tay.
- **SDK**: phần thừa mô tả theo từng bước gộp, dẫn tới ví dụ gộp dây chuyền ở mục 2.

**Đo lại** (`merge_bench`, home1, cùng lệnh mục 4; bảng 1 có thêm hình dạng "lưới 8x4 rải lặp 312 lần
(9 984)": 32 hình khác nhau lặp lại, ca tốn nhất của phép khử trùng tuyến tính, vẫn ở trần nên đi phép gộp
tham lam). Ba lần chạy: C 09:45 (load 4,8 → 9,0), D 09:49 (load 13,9 → 10,9), F 10:06 (load 5,8 → 3,9,
đúng mã cuối; C và D khác mã cuối ở một dòng không đáng kể: kiểm "có hình hợp lệ" bằng cờ thay vì so với
giá trị trung hoà). Phần thừa và số hình đầu ra của các hình dạng cũ không đổi (kiểm từng hàng K = 8).

| Hình dạng | p50 (25 cấu hình) C / D / F µs | p95 tối đa C / D / F µs |
|---|---:|---:|
| tới 32 vùng (mọi hình dạng ở trần) | <= 43,2 / <= 50,5 / <= 24,0 | 49,2 / 52,7 / 26,4 |
| lưới 100x100 rải (10 000, vượt trần) | 44,4–50,7 / 59,3–59,7 / 44,3–50,7 | 79,1 / 120,0 / 67,5 |
| vượt trần 48–64 hình (lưới 8x8, chứa 63, 48 hàng chữ) | 0,65–1,03 / 0,84–1,75 / 0,58–0,92 | 1,66 / 1,91 / 1,14 |
| lưới 8x4 rải lặp 312 lần (9 984) | 135,6–138,8 / 181,8–188,1 / 135,6–147,1 | 166,0 / 357,6 / 225,0 |

- **Ngân sách <= 0,1 ms p50 cho <= 32 vùng: ĐẠT** (tối đa 50,5 µs, lần D máy ồn).
- **Ngân sách <= 0,3 ms p50 cho 10 000 vùng nhỏ không chồng: ĐẠT**, 44–60 µs p50 (p95 tối đa 0,12 ms).
  Thấp hơn r0 (121–162 µs) nhưng r0 cũng có lần 66 µs ở phiên ít tải: không kết luận mã mới nhanh hơn.
  Khử trùng dừng ở hình khác nhau thứ 33, phần còn lại chỉ kẹp và lấy hình bao.
- Ca lặp 9 984 hình (ngoài ngân sách đã đặt): p50 136–188 µs; p95 tới 0,36 ms ở lần D (load 13,9), vượt
  0,3 ms ở p95. Damage thật không gặp ca này (`into_damage` khử trùng trước, nên đầu vào ở đây không có
  bản lặp).
- Đã thử và BỎ: giữ tập hình đã sắp và tìm nhị phân (lần 09:54, load 10,0 → 6,7): ca lặp chậm hơn rõ,
  435–456 µs p50 (p95 472), các ca khác tương đương. So sánh thứ tự từ điển trên 4 `i64` rẽ nhánh khó
  đoán, còn `contains` so bằng dừng sớm. Giữ so tuyến tính.
- Bảng 2 (bỏ trần, lần F): n = 32 tốn nhất 26,3 µs p50; n = 64 tốn nhất 152,7 µs: kết luận trần 32 không
  đổi.
