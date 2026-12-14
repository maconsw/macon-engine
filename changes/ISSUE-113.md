# ISSUE-113: `fixed_scene_stats_are_pinned` phụ thuộc font hệ thống

`tests/resource_snapshot.rs` `fixed_scene_stats_are_pinned` đòi `glyph_cache_entries == 10`, xanh trên CI
GitHub nhưng ra 9 trên home1 (Linux, llvmpipe). Gate engine trên home1 vì thế chạy với
`--skip fixed_scene_stats_are_pinned`. Sau thay đổi này test không còn đọc font hệ thống và gate chạy
KHÔNG skip.

## 1. Nguyên nhân gốc

Không phải lỗi engine. Số mục cache glyph là số `CacheKey` khác nhau (`gpu/text_render.rs`, `slots`), và
khoá của cosmic-text 0.19 gồm font, glyph, cỡ và ô dưới-pixel (`SubpixelBin`, 4 ô theo phần lẻ của x và y)
của vị trí bút. Hai lần xuất hiện của cùng một ký tự chỉ dùng chung một mục khi rơi vào cùng ô dưới-pixel,
và vị trí bút phụ thuộc advance (và kerning) của font. Cảnh cũ dàn `"Tiếng Việt"` cỡ 14 px bằng
`TextSystem::new()`, tức font của máy:

- `FontSystem::new()` của cosmic-text đặt cứng họ `sans-serif` là `"Open Sans"`; máy không có font đó thì
  dùng danh sách dự phòng chung (`"Noto Sans"`, `"DejaVu Sans"`, ...). Font thật được dùng vì thế phụ
  thuộc máy.
- home1 chỉ có `/usr/share/fonts/truetype/dejavu` (3 họ DejaVu, 6 face), không có fontconfig
  (`fc-match`/`fc-list` không tồn tại).

Thí nghiệm có kiểm soát trên home1 (bản sao tạm ngoài worktree, đã xoá): một unit test thăm dò in từng
glyph của `layout_spans("Tiếng Việt", 14 px)` (font, glyph id, ô dưới-pixel) và số khoá khác nhau.

| Hệ thống chữ | Font thật | Glyph | Khoá khác nhau | Vì sao |
|---|---|---|---|---|
| `TextSystem::new()` | DejaVu Sans (họ `sans-serif` = `"Open Sans"`, không có) | 10 | 9 | hai `i` (x = 8 và 52) cùng ô `Zero` nên chung một mục |
| `with_font_data(DejaVuSans.ttf)` (tệp của home1) | DejaVu Sans | 10 | 9 | giống hệt dòng trên, từng glyph và từng ô |
| `with_font_data(BeVietnamPro-Regular.ttf)` | Be Vietnam Pro | 10 | 10 | hai `i` ở ô `Zero` (x = 9) và `Two` (x = 51) |

Cùng lần chạy, test gốc ra đúng 9 ≠ 10 ở `resource_snapshot.rs:88`. Đổi font là đổi số đếm; nạp đúng tệp
DejaVu thay cho font hệ thống cho cùng kết quả, nên không có yếu tố môi trường nào khác (thứ tự dò font,
ghép cụm, khoá cache) tham gia. `ế`/`ệ` là glyph dựng sẵn ở cả hai font (một glyph mỗi ký tự).

Chưa kiểm: font mà CI GitHub (ubuntu) thật sự dùng. Log CI không in danh sách glyph (test xanh, không in
gì) và không đẩy được probe lên CI. Chỉ biết CI ra 10. Windows không chạy được (không cargo trên máy dev);
trên Windows `TextSystem::new()` đặt `SansSerif` = Segoe UI nên số đếm có thể khác nữa.

## 2. Sửa (chỉ test)

`tests/resource_snapshot.rs`:

- Hệ thống chữ là `TextSystem::with_font_data(MaconTestMono.ttf)` (font tổng hợp đã có trong repo, dùng ở
  `tests/alpha_pixels.rs`: 1000 đơn vị/em, mọi advance 600, không `GPOS`/`GSUB`/`kern`), cho cả
  `fixed_scene_stats_are_pinned` lẫn `over_budget_scene_drops_are_counted_and_reported`. Không thêm tệp,
  không thêm phụ thuộc.
- Dòng chữ `"state test"` cỡ 10 px: advance 6 px, số nguyên, nên mọi glyph ở ô `Zero` và số mục bằng số ký
  tự khác nhau: `s t a ␠ e` = 5 mục cho 10 glyph (phép đếm ghi ở hằng `GLYPH_CACHE_ENTRIES`). Ký tự lặp
  nhiều (`t` bốn lần, `s` và `e` hai lần) để font tỉ lệ gần như chắc chắn cho số khác.
- Điều kiện của phép đếm được kiểm: `text_system()` đòi dòng chữ rộng đúng 60 px (sai số 0,001 px).
- `over_budget_...`: vẫn 10 glyph bị bỏ, tổng 12 (1 hình + 10 glyph + 1 viewport), ghi rõ trong chú thích.
- Các số khác của test (texture viewport, buffer, byte GPU, diagnostics) không đổi.

## 3. Đột biến (home1, llvmpipe)

Mỗi đột biến là một bản sao của test trong bản sao tạm của worktree (đã xoá), chạy
`MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test <đột biến>`:

| Đột biến | Kết quả |
|---|---|
| font nhúng đổi sang Be Vietnam Pro | đỏ (exit 101): dòng chữ rộng 46,98 px ≠ 60 |
| như trên, bỏ phép kiểm độ rộng | đỏ (exit 101): `glyph_cache_entries` 9 ≠ 5 |
| font hệ thống (`TextSystem::new()`) | đỏ (exit 101): rộng 47,71 px ≠ 60 |
| như trên, bỏ phép kiểm độ rộng | đỏ (exit 101): 9 ≠ 5 |
| kỳ vọng 6 | đỏ (exit 101): 5 ≠ 6 |
| kỳ vọng 4 | đỏ (exit 101): 5 ≠ 4 |

Bỏ đi: dòng chữ thử đầu tiên `"macon test"` (9 mục với font nhúng). Với Be Vietnam Pro nó cũng ra 9, nên
đột biến "đổi font, bỏ phép kiểm độ rộng" vẫn xanh: con số một mình không bắt được việc đổi font. Mô phỏng
bằng fontTools (advance, không kerning) dự đoán 10 cho trường hợp đó, sai so với số đo thật, nên không dùng
mô phỏng làm bằng chứng.

## 4. Đã chạy

- home1, `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test resource_snapshot` 10 lần liên
  tiếp (dừng ở lần đỏ đầu tiên): 10/10 xanh, 3 test mỗi lần.
- home1, gate engine KHÔNG skip, không lọc: `cargo fmt --check && cargo clippy --workspace --all-targets
  --locked -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked &&
  MACON_REQUIRE_GPU=1 cargo test --workspace --locked && python3 tools/check_boundaries.py`:
  `REMOTE_EXIT=0`; 37 dòng `test result: ok`; lib 563 qua, 6 bỏ qua (`#[ignore]`); log không có `FAILED`,
  `panicked`, `SKIPPED`, `HANG` (đếm trên log đã lưu, sau khi chạy).
- Cục bộ: `cargo fmt --all`, `python tools/generate_codemap.py` rồi `--check` (khớp, CODEMAP không đổi),
  `python tools/check_user_docs.py`.

## 5. Gate

Lệnh gate engine trên home1 không còn `--skip fixed_scene_stats_are_pinned`. Trong repo không tệp cấu hình
nào có skip này; `.github/workflows` cũng không. Các lệnh có skip trong `changes/E-D1.md` và
`changes/E-D2.md` là bản ghi lệnh đã chạy lúc đó nên giữ nguyên, kèm ghi chú dẫn về đây. Brief của PM
ngoài repo (`pm/macon-engine/plans/briefs/`) còn lệnh có skip: PM sửa.
