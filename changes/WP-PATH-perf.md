# WP-PATH b9: số đo hiệu năng theo đăng ký 7.1

Đầu ra của `changes/WP-PATH-perf/parse.py` cho các lượt home1 ngày 2026-12-19 (giờ home1), số giữ nguyên văn. Bố cục có
hai chỗ sửa: tiêu đề Markdown hạ một bậc (thêm một `#`) để nằm dưới tiêu đề mục của tệp này, và từ b9 fix3 các dòng máy đọc
được dời xuống khối mã sau bảng. Quy tắc, đăng ký
trước khi đo: `WP-PATH.md` mục 7.1 (commit `5542440`; kit `8de3d95`, chế độ `path` của `frame_report` `57219d3`). Kết
luận và cách đọc: `WP-PATH.md` mục 10, b9.

**b9 fix1 (2026-12-20).** Hai lượt `path-b9-p1`, `path-b9-p2` dưới đây **bỏ vì sai lệch thứ tự** (khối `miss`/`hit` không
đảo theo vòng như 7.1 đăng ký: mỗi vòng ngoài là một tiến trình `--rounds 1`, vòng trong luôn là 0); số của chúng giữ
nguyên văn nhưng không dùng cho kết luận nào. Kết luận của chế độ `path` lấy từ hai lượt đo lại `path-b9-pfix1`,
`path-b9-pfix2` ở mục "b9 fix1" cuối phần `path` (sau "Kết luận hai lượt `path`" của b9). ABBA `Off`/`Auto` và kiểm
thước đo không bị ảnh hưởng.

**b9 fix2 (2026-12-20).** Không đo thêm. Kit và parser kiểm từng trường của log theo bảng ràng buộc chéo; mọi lượt dùng ở
trên (gauge, `off1`, `off2b`, `auto1`, `pfix1`, `pfix2`) đọc lại bằng parser cuối ra cùng kết luận; cách đọc log cũ ở mục
"b9 fix2" trước phần số thô.

**b9 fix3 (2026-12-20).** Không đo thêm. Phần kiểm chứng của kit được thiết kế lại: mô hình tham chiếu viết độc lập và
đột biến hoá tự động (`test_property.py`). Đọc lại mọi lượt trên bằng parser cuối: kết luận không đổi. Chi tiết ở mục
"b9 fix3" trước phần số thô.

- **Cây ABBA, kiểm thước đo** (dựng NGOÀI repo bằng công cụ của `5542440`):
  `bash changes/WP-PATH-perf/prepare.sh abba <thư mục> 9e3c9eb0fc1b8178fc10ccb88e52196b19bbdb85
  78b0fb4185760d11cb6cd01922e3ea1a68d23440`. A = `git archive 9e3c9eb` (`origin/main` sau b8, cấu hình `Off`); B =
  `git archive 78b0fb4` (`main` ngay trước b3); A' = `git archive 9e3c9eb`. `frame_report.rs` giống hệt ở ba cây (`cmp`
  trong `run.sh`).
- **Cây `Auto`**: `prepare.sh auto` cùng hai SHA. A và A' thêm đúng một dòng
  `.with_msaa(macon_engine::graphics::msaa::Msaa::Auto)` sau `.with_profile_level(level)` (hàm `renderer` của
  `frame_report.rs`); B giữ nguyên (ở B chưa có `Msaa::Auto`). `run.sh` kiểm: bỏ dòng vá thì tệp của A trùng tệp của B.
- **Cây `path`**: `prepare.sh path <thư mục> 9e3c9eb…` = `git archive 5542440` (mã sản phẩm giống `9e3c9eb`: `git diff
  --quiet` trên `crates/macon-engine/src`, hai `Cargo.toml`, `Cargo.lock`) cộng hai probe `cfg(test)` của kit chép vào
  `src/graphics/path/perf_probe.rs`, `src/offscreen/perf_probe.rs` (chỉ trong cây đo).
- Mỗi cây ABBA một `CARGO_TARGET_DIR` (`target/A`, `target/B`, `target/A2`); ở cả năm lượt ABBA/kiểm thước đo, dòng
  `Compiling macon-engine` nêu đúng thư mục của cây và `TREE_CHECK_OK`. SHA-256 `frame_report` release:
  - `Off` (kiểm thước đo, ABBA 1, ABBA 2 bỏ, ABBA 2 chạy lại; giống nhau ở bốn lượt): A = A' = `7aa274bc…c5260e416`, B = `fad9d668…6de0b85cc29e`;
  - `Auto`: A = A' = `af85b5ff…eb618f6911`, B = `fad9d668…6de0b85cc29e` (cùng B của `Off`).
  - `path` P1 và P2: `frame_report` = `1927db74…5c31aea` ở cả hai; bản test release của lib (gồm probe) P1
    `be0623ea…5d645a5989`, P2 `b92ce62f…cf98d12` (cùng mã; khác vì đường dẫn cây khác nhau được nhúng vào bản test,
    `frame_report` thì trùng).
- 6 lần mỗi vòng ABBA (2 A, 2 B, 2 A'), vòng chẵn A B B A, lẻ B A A B, A' chèn đối xứng xoay ba vị trí; mỗi lần
  `frame_report overhead --software --rounds 2` rồi `frame_report viewports --software --rounds 2`. `path`: 5 vòng, mỗi
  vòng `frame_report path --software --rounds 1 --frames 60` rồi bản test release `perf_probe --nocapture
  --test-threads=1` (`MACON_REQUIRE_GPU=1`). Mọi lượt: `taskset` lõi 24–27 (`nproc` 28), `LP_NUM_THREADS=4`, bản
  release, adapter llvmpipe (LLVM 15.0.7, 256 bits).
- Số llvmpipe, KHÔNG phải ms GPU thật. Ngân sách GPU trên RTX là nợ #116, không tuyên bố đạt.

| Lượt | Lệnh (`remote-check.sh`, tên) | Bắt đầu | loadavg đầu / cuối | Kết quả |
|---|---|---|---|---|
| kiểm thước đo | `MODE=gauge bash changes/WP-PATH-perf/run.sh` (`path-b9-gauge`) | 10:37 | 0,23 / 2,21 | `GAUGE=PASS`, `RUN_DONE status=0`, `REMOTE_EXIT=0` |
| ABBA `Off` 1 | `MODE=abba bash changes/WP-PATH-perf/run.sh` (`path-b9-off1`) | 11:04 | 0,25 / 3,03 | `PARSE_RC=0`, `RUN_DONE status=0`, `REMOTE_EXIT=0` |
| ABBA `Off` 2 (**bỏ**) | `MODE=abba bash changes/WP-PATH-perf/run.sh` (`path-b9-off2`) | 12:21 | 0,28 / 2,88 | `PARSE_RC=0`, `RUN_DONE status=0`, `REMOTE_EXIT=0`; vòng 14, 15 `tải_ngoài` 6,018 / 3,029 lõi: có tiến trình khác giữa lượt, không dùng |
| ABBA `Auto` | `MODE=abba bash changes/WP-PATH-perf/run.sh` (`path-b9-auto1`) | 13:37 | 0,23 / 2,62 | `PARSE_RC=0`, `VERDICT_ONE_RC=0`, `RUN_DONE status=0`, `REMOTE_EXIT=0` |
| `path` P1 (**bỏ**, b9 fix1) | `MODE=path bash changes/WP-PATH-perf/run.sh` (`path-b9-p1`) | 14:53 | 0,27 / 3,87 | `PARSE_RC=0`, `RUN_DONE status=0`, `REMOTE_EXIT=0`; bỏ vì sai lệch thứ tự `miss`/`hit` |
| `path` P2 (**bỏ**, b9 fix1) | `MODE=path bash changes/WP-PATH-perf/run.sh` (`path-b9-p2`) | 15:13 | 0,24 / 3,00 | `PARSE_RC=0`, `RUN_DONE status=0`, `REMOTE_EXIT=0`; bỏ vì sai lệch thứ tự `miss`/`hit` |
| ABBA `Off` 2, chạy lại | `MODE=abba bash changes/WP-PATH-perf/run.sh` (`path-b9-off2b`) | 15:35 | 0,22 / 2,03 | `PARSE_RC=0`, `RUN_DONE status=0`, `REMOTE_EXIT=0` |

"loadavg đầu" là dòng `loadavg at start` của `run.sh`, sau khi chờ loadavg 1 phút < 0,30 (`LOAD_WAIT=ok` ở mọi lượt);
"cuối" là `loadavg at end` (gồm tải của chính bench). Mọi lượt: `OTHERS_START=0` và `OTHERS_END=0` (không tiến trình
`cargo build|test|run|check|clippy|doc`, `rustc`, `frame_report`, `perf_probe`, `measure.sh`, `bisect.sh` nào khác lúc
bắt đầu và kết thúc); các lượt chạy nối tiếp, không chồng nhau, và không có lệnh cargo nào khác của b9 trên home1 trong
lúc đo. `tải_ngoài` lớn nhất mỗi vòng ở các lượt dùng: ABBA 1 0,044, ABBA 2 chạy lại 0,040, `Auto` 0,039, `path`
pfix1 0,051, pfix2 0,049 lõi (không vòng nào bị loại vì tải; hai lượt `path` dùng là pfix1/pfix2 của b9 fix1, xem mục
dưới). Hai lượt P1 0,047 và P2 0,050 lõi là số lịch sử của lượt đã bỏ, không vào kết luận. Lượt `path-b9-off2` có vòng 14 và 15 ở 6,018 và 3,029 lõi (loadavg thô 8,47):
một tiến trình khác chạy giữa lượt, bắt đầu sau `OTHERS_START` và xong trước `OTHERS_END`. Quy tắc 7.3 vẫn loại hai vòng
đó, nhưng theo yêu cầu của b9 (lượt có tiến trình khác không dùng được) cả lượt bị bỏ và chạy lại thành `path-b9-off2b`.
Bảng tải của lượt bỏ ở cuối tệp; không số nào của nó vào kết luận.

Kết luận tính lại cục bộ trên các log bench tách từ đầu ra của từng lượt (từ dòng `CLK_TCK` tới trước `BENCH_RC=`):
`parse.py --gauge`, `parse.py --verdict <off1> <off2b> --rounds 24`, `parse.py --verdict-one <auto1> --rounds 24`,
`parse.py --path-verdict <p1> <p2> --rounds 5`, đều mã 0. Đầu ra `--rows`, `--gauge`, `--path` tính lại cục bộ giống
từng dòng đầu ra `run.sh` in trên home1 (so bằng `diff --strip-trailing-cr`).

Trước các lượt trên có ba lượt thử kit trên cây làm việc, chưa commit (`path-b9-dry1`: clippy đỏ vì kiểu phức tạp và
`duplicate_mod` của probe; `path-b9-dry2`: một vòng `path`, dừng ở B4 headless; `path-b9-dry3`: một vòng `path` đủ, mã
0). Số của chúng không dùng (WP-PATH.md mục 7.1 và mục 10, b9).

## Kiểm thước đo (`path-b9-gauge`, `parse.py --gauge`)

k tiến trình bận một lõi (vòng lặp rỗng, ghim lõi 0..k−1), dải đăng ký: k = 0 ⇒ < 0,25; k = 1 ⇒ 0,75..1,25; k = 2 ⇒
1,75..2,25.

| vòng | tiến trình bận | tải_ngoài (lõi) | loadavg thô | Δt s | CPU bench (lõi) | busy (lõi) | loại vì tải |
|---:|---:|---:|---:|---:|---:|---:|---|
| 0 | 0 | 0.123 | 2.99 | 163.9 | 2.503 | 2.625 | không |
| 1 | 1 | 1.128 | 3.12 | 166.8 | 2.496 | 3.624 | có |
| 2 | 2 | 2.037 | 4.68 | 166.4 | 2.495 | 4.532 | có |
| 3 | 2 | 2.042 | 4.46 | 166.8 | 2.493 | 4.535 | có |
| 4 | 1 | 1.047 | 4.43 | 165.2 | 2.489 | 3.536 | có |
| 5 | 0 | 0.037 | 3.70 | 161.2 | 2.489 | 2.527 | không |

```text
GAUGE_K0 vòng=2 tải_ngoài=0.123, 0.037
GAUGE_K1 vòng=2 tải_ngoài=1.128, 1.047
GAUGE_K2 vòng=2 tải_ngoài=2.037, 2.042
GAUGE=PASS
```

## Hai lượt ABBA `Off` và kết luận 7.3 (`parse.py --verdict bench-off1.log bench-off2b.log --rounds 24`)

Lượt 1 = `path-b9-off1`, lượt 2 = `path-b9-off2b`.

## Lượt 1: bench-off1.log

24 vòng đủ 6 lần chạy (2 A, 2 B, 2 A2); vòng nhiễm: hai lần cùng loại chênh > 3 % (theo số đo) hoặc tải_ngoài >= 1.0 lõi (loadavg thô chỉ báo cáo)
Vòng tải_ngoài >= 1.0 (loại mọi số đo): 0/24

| vòng | tải_ngoài (lõi) | loadavg thô | Δt s | CPU bench (lõi) | busy (lõi) | loại vì tải |
|---:|---:|---:|---:|---:|---:|---|
| 0 | 0.037 | 2.63 | 160.1 | 2.489 | 2.526 | không |
| 1 | 0.034 | 2.63 | 164.1 | 2.466 | 2.501 | không |
| 2 | 0.033 | 2.60 | 160.4 | 2.491 | 2.524 | không |
| 3 | 0.039 | 2.73 | 160.0 | 2.497 | 2.536 | không |
| 4 | 0.037 | 2.73 | 160.6 | 2.488 | 2.525 | không |
| 5 | 0.044 | 2.46 | 161.8 | 2.481 | 2.525 | không |
| 6 | 0.044 | 2.39 | 160.4 | 2.487 | 2.531 | không |
| 7 | 0.032 | 2.57 | 159.4 | 2.497 | 2.529 | không |
| 8 | 0.039 | 2.57 | 161.0 | 2.482 | 2.521 | không |
| 9 | 0.032 | 2.30 | 161.1 | 2.485 | 2.516 | không |
| 10 | 0.035 | 2.68 | 159.8 | 2.487 | 2.522 | không |
| 11 | 0.036 | 2.90 | 160.6 | 2.492 | 2.527 | không |
| 12 | 0.034 | 2.90 | 160.2 | 2.488 | 2.522 | không |
| 13 | 0.032 | 2.56 | 161.1 | 2.488 | 2.520 | không |
| 14 | 0.044 | 2.71 | 160.9 | 2.487 | 2.532 | không |
| 15 | 0.029 | 2.93 | 160.2 | 2.486 | 2.516 | không |
| 16 | 0.040 | 2.93 | 160.7 | 2.487 | 2.527 | không |
| 17 | 0.036 | 3.45 | 161.3 | 2.482 | 2.518 | không |
| 18 | 0.035 | 3.45 | 161.0 | 2.486 | 2.521 | không |
| 19 | 0.039 | 2.65 | 161.7 | 2.483 | 2.522 | không |
| 20 | 0.022 | 2.65 | 160.7 | 2.488 | 2.510 | không |
| 21 | 0.036 | 2.32 | 160.2 | 2.495 | 2.531 | không |
| 22 | 0.033 | 2.88 | 160.5 | 2.486 | 2.519 | không |
| 23 | 0.037 | 3.03 | 160.5 | 2.492 | 2.529 | không |

### A (nhánh) / B (main), chưa lọc

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 24 | +0.30 | -1.21..+1.66 | -4.35..+3.46 | 14/24 | 31.357 / 31.186 | 0 |
| render:Counters | 24 | +0.29 | -0.87..+1.25 | -3.21..+2.97 | 14/24 | 31.599 / 31.381 | 0 |
| render:Timings | 24 | -0.36 | -1.25..+0.36 | -3.45..+2.86 | 9/24 | 31.473 / 31.581 | 0 |
| render:GpuTimings | 24 | +0.27 | -1.14..+1.60 | -2.17..+4.41 | 14/24 | 29.306 / 29.223 | 0 |
| encode:Timings | 24 | -1.05 | -4.30..+2.37 | -9.16..+13.57 | 10/24 | 2.944 / 2.982 | 0 |
| encode:GpuTimings | 24 | +1.12 | -2.33..+3.56 | -6.77..+9.29 | 14/24 | 2.680 / 2.643 | 0 |
| vp:render:M0 | 24 | +0.03 | -1.13..+0.82 | -3.12..+4.54 | 12/24 | 5.912 / 5.908 | 0 |
| vp:render:M4 | 24 | -0.32 | -1.35..+0.44 | -3.37..+2.76 | 9/24 | 7.152 / 7.162 | 0 |
| vp:render:M15 | 24 | +0.33 | -0.53..+0.91 | -3.07..+4.93 | 16/24 | 11.144 / 11.126 | 0 |
| vp:render95:M0 | 24 | +0.41 | -0.78..+1.36 | -2.99..+3.32 | 15/24 | 7.277 / 7.258 | 0 |
| vp:render95:M4 | 24 | -0.21 | -1.01..+0.75 | -2.78..+3.29 | 10/24 | 9.012 / 9.021 | 0 |
| vp:render95:M15 | 24 | +0.54 | -0.10..+1.50 | -2.15..+3.41 | 16/24 | 13.791 / 13.684 | 0 |
| vp:encode:M0 | 24 | +0.95 | -0.16..+4.01 | -1.91..+7.10 | 13/24 | 0.079 / 0.078 | 0 |
| vp:encode:M4 | 24 | +0.79 | +0.30..+1.30 | -2.32..+2.81 | 18/24 | 0.127 / 0.126 | 0 |
| vp:encode:M15 | 24 | +0.41 | -0.21..+0.93 | -1.81..+2.51 | 15/24 | 0.243 / 0.242 | 0 |

### A (nhánh) / B (main), đã loại vòng nhiễm

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 14 | +0.63 | -1.13..+1.68 | -4.35..+3.46 | 10/14 | 31.456 / 31.145 | 10 |
| render:Counters | 17 | +0.09 | -0.89..+1.18 | -3.21..+2.95 | 9/17 | 31.665 / 31.532 | 7 |
| render:Timings | 16 | -0.27 | -1.43..+1.42 | -3.45..+2.86 | 7/16 | 31.564 / 31.595 | 8 |
| render:GpuTimings | 11 | +0.12 | -1.03..+0.52 | -2.11..+1.33 | 6/11 | 29.323 / 29.281 | 13 |
| encode:Timings | 4 | +2.47 | -2.60..+8.56 | -4.53..+13.57 | 2/4 | 3.044 / 2.996 | 20 |
| encode:GpuTimings | 0 | — | — | — | — | — | 24 |
| vp:render:M0 | 17 | -0.01 | -1.41..+0.51 | -2.35..+3.96 | 8/17 | 5.907 / 5.908 | 7 |
| vp:render:M4 | 12 | -0.08 | -1.13..+1.00 | -2.92..+2.76 | 6/12 | 7.147 / 7.151 | 12 |
| vp:render:M15 | 16 | +0.40 | -0.14..+0.93 | -1.26..+3.26 | 11/16 | 11.138 / 11.102 | 8 |
| vp:render95:M0 | 12 | +0.35 | -0.28..+1.36 | -2.99..+1.77 | 7/12 | 7.286 / 7.292 | 12 |
| vp:render95:M4 | 18 | -0.11 | -0.89..+0.69 | -2.34..+3.29 | 8/18 | 9.012 / 9.020 | 6 |
| vp:render95:M15 | 22 | +0.54 | -0.09..+1.42 | -1.24..+2.22 | 15/22 | 13.791 / 13.674 | 2 |
| vp:encode:M0 | 11 | +1.97 | +0.32..+4.21 | -1.91..+5.88 | 8/11 | 0.079 / 0.077 | 13 |
| vp:encode:M4 | 21 | +0.80 | +0.40..+1.59 | -0.40..+2.81 | 17/21 | 0.127 / 0.126 | 3 |
| vp:encode:M15 | 22 | +0.52 | +0.00..+1.13 | -0.62..+2.51 | 15/22 | 0.243 / 0.242 | 2 |

### A / A' (sàn nhiễu A/A), chưa lọc

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 24 | +0.63 | -0.32..+1.31 | -7.49..+3.48 | 15/24 | 31.357 / 31.074 | 0 |
| render:Counters | 24 | +0.66 | -0.99..+1.91 | -9.99..+2.87 | 14/24 | 31.599 / 31.457 | 0 |
| render:Timings | 24 | +0.38 | -0.82..+0.99 | -5.85..+1.98 | 13/24 | 31.473 / 31.393 | 0 |
| render:GpuTimings | 24 | +0.78 | -0.32..+1.58 | -5.41..+5.65 | 17/24 | 29.306 / 29.095 | 0 |
| encode:Timings | 24 | +2.56 | -3.23..+3.81 | -10.09..+6.55 | 17/24 | 2.944 / 2.919 | 0 |
| encode:GpuTimings | 24 | +1.44 | -1.50..+4.56 | -6.23..+12.33 | 17/24 | 2.680 / 2.621 | 0 |
| vp:render:M0 | 24 | -0.04 | -1.51..+1.42 | -3.22..+4.81 | 12/24 | 5.912 / 5.922 | 0 |
| vp:render:M4 | 24 | +0.07 | -0.74..+1.06 | -2.14..+2.50 | 12/24 | 7.152 / 7.123 | 0 |
| vp:render:M15 | 24 | +0.44 | -0.86..+1.05 | -2.20..+6.12 | 14/24 | 11.144 / 11.127 | 0 |
| vp:render95:M0 | 24 | +0.27 | -0.66..+0.79 | -4.42..+4.88 | 13/24 | 7.277 / 7.284 | 0 |
| vp:render95:M4 | 24 | -0.02 | -0.46..+1.16 | -3.04..+2.90 | 12/24 | 9.012 / 8.974 | 0 |
| vp:render95:M15 | 24 | +0.39 | -0.16..+1.38 | -1.73..+3.59 | 16/24 | 13.791 / 13.677 | 0 |
| vp:encode:M0 | 24 | -0.31 | -2.01..+1.26 | -6.06..+6.41 | 9/24 | 0.079 / 0.080 | 0 |
| vp:encode:M4 | 24 | -0.39 | -1.17..+0.40 | -1.95..+1.20 | 9/24 | 0.127 / 0.127 | 0 |
| vp:encode:M15 | 24 | -0.31 | -0.62..+0.41 | -1.63..+1.45 | 7/24 | 0.243 / 0.244 | 0 |

### A / A' (sàn nhiễu A/A), đã loại vòng nhiễm

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 14 | +0.84 | -0.19..+1.81 | -0.95..+3.48 | 9/14 | 31.380 / 31.024 | 10 |
| render:Counters | 13 | +0.83 | -0.94..+2.02 | -3.23..+2.87 | 8/13 | 31.709 / 31.433 | 11 |
| render:Timings | 13 | -0.27 | -0.92..+0.82 | -3.47..+1.78 | 5/13 | 31.483 / 31.588 | 11 |
| render:GpuTimings | 11 | +0.90 | +0.31..+1.61 | -0.83..+2.75 | 9/11 | 29.289 / 29.059 | 13 |
| encode:Timings | 3 | +2.81 | +2.52..+4.47 | +2.23..+6.14 | 3/3 | 2.984 / 2.919 | 21 |
| encode:GpuTimings | 3 | +4.37 | +0.63..+4.76 | -3.11..+5.14 | 2/3 | 2.688 / 2.614 | 21 |
| vp:render:M0 | 13 | +0.35 | -1.95..+1.28 | -3.22..+4.81 | 7/13 | 5.931 / 5.922 | 11 |
| vp:render:M4 | 12 | +0.07 | -0.77..+1.14 | -2.14..+2.50 | 6/12 | 7.131 / 7.110 | 12 |
| vp:render:M15 | 17 | -0.52 | -1.24..+0.69 | -2.20..+1.62 | 8/17 | 11.138 / 11.144 | 7 |
| vp:render95:M0 | 9 | +0.25 | -1.12..+1.34 | -3.15..+2.37 | 5/9 | 7.275 / 7.300 | 15 |
| vp:render95:M4 | 17 | +0.11 | -0.29..+1.33 | -1.43..+2.90 | 10/17 | 9.017 / 8.967 | 7 |
| vp:render95:M15 | 21 | +0.24 | -0.29..+1.38 | -1.73..+3.33 | 13/21 | 13.791 / 13.699 | 3 |
| vp:encode:M0 | 13 | +0.64 | -0.64..+1.31 | -3.12..+2.53 | 7/13 | 0.079 / 0.079 | 11 |
| vp:encode:M4 | 21 | -0.40 | -1.17..+0.40 | -1.95..+1.20 | 8/21 | 0.127 / 0.128 | 3 |
| vp:encode:M15 | 22 | -0.31 | -0.62..+0.41 | -1.63..+1.45 | 7/22 | 0.243 / 0.244 | 2 |

### Quy tắc 7.3 của lượt này (bảy số đo bị ràng buộc, chỉ vòng sạch)

| số đo | vòng sạch A/B | trung vị A/B % | vòng sạch A/A' | IQR A/A' % | max abs A/A' % | đủ phân giải |
|---|---:|---:|---:|---:|---:|---|
| render:Off | 14 | +0.63 | 14 | -0.19..+1.81 | 3.48 | có |
| render:Counters | 17 | +0.09 | 13 | -0.94..+2.02 | 3.23 | không |
| render:Timings | 16 | -0.27 | 13 | -0.92..+0.82 | 3.47 | có |
| render:GpuTimings | 11 | +0.12 | 11 | +0.31..+1.61 | 2.75 | có |
| vp:render:M0 | 17 | -0.01 | 13 | -1.95..+1.28 | 4.81 | có |
| vp:render:M4 | 12 | -0.08 | 12 | -0.77..+1.14 | 2.50 | có |
| vp:render:M15 | 16 | +0.40 | 17 | -1.24..+0.69 | 2.20 | có |

### Dòng `khung cuối` (mọi lần chạy)

- Off: `0 primitive, 0 lượt vẽ, 0 pass, 0 byte instance, 0 byte tải lên` ở A, A2, B
- Counters: `60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên` ở A, A2, B
- Timings: `60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên` ở A, A2, B
- GpuTimings: `60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên` ở A, A2, B
- M0: `400 primitive, 1 lượt vẽ, 1 pass, 25600 byte instance` ở A, A2, B
- M4: `524 primitive, 9 lượt vẽ, 5 pass, 33536 byte instance` ở A, A2, B
- M15: `865 primitive, 31 lượt vẽ, 16 pass, 55360 byte instance` ở A, A2, B

```text
FRAME_COUNTERS_SAME=1
```

## Lượt 2: bench-off2b.log

24 vòng đủ 6 lần chạy (2 A, 2 B, 2 A2); vòng nhiễm: hai lần cùng loại chênh > 3 % (theo số đo) hoặc tải_ngoài >= 1.0 lõi (loadavg thô chỉ báo cáo)
Vòng tải_ngoài >= 1.0 (loại mọi số đo): 0/24

| vòng | tải_ngoài (lõi) | loadavg thô | Δt s | CPU bench (lõi) | busy (lõi) | loại vì tải |
|---:|---:|---:|---:|---:|---:|---|
| 0 | 0.036 | 2.04 | 160.1 | 2.494 | 2.530 | không |
| 1 | 0.038 | 2.04 | 160.0 | 2.487 | 2.525 | không |
| 2 | 0.030 | 2.65 | 160.0 | 2.491 | 2.522 | không |
| 3 | 0.027 | 2.86 | 159.7 | 2.494 | 2.521 | không |
| 4 | 0.034 | 2.86 | 159.5 | 2.494 | 2.528 | không |
| 5 | 0.036 | 2.66 | 160.0 | 2.493 | 2.528 | không |
| 6 | 0.026 | 2.66 | 160.3 | 2.492 | 2.518 | không |
| 7 | 0.034 | 2.33 | 160.4 | 2.490 | 2.524 | không |
| 8 | 0.037 | 2.55 | 159.6 | 2.496 | 2.533 | không |
| 9 | 0.037 | 2.55 | 159.4 | 2.494 | 2.530 | không |
| 10 | 0.034 | 2.34 | 159.6 | 2.494 | 2.527 | không |
| 11 | 0.034 | 2.07 | 159.8 | 2.495 | 2.530 | không |
| 12 | 0.027 | 2.78 | 160.2 | 2.491 | 2.518 | không |
| 13 | 0.029 | 2.78 | 159.8 | 2.489 | 2.519 | không |
| 14 | 0.028 | 2.58 | 160.1 | 2.490 | 2.518 | không |
| 15 | 0.039 | 2.58 | 163.3 | 2.470 | 2.509 | không |
| 16 | 0.035 | 2.35 | 159.4 | 2.491 | 2.526 | không |
| 17 | 0.024 | 2.30 | 158.9 | 2.501 | 2.525 | không |
| 18 | 0.034 | 2.30 | 160.5 | 2.487 | 2.521 | không |
| 19 | 0.040 | 2.22 | 159.3 | 2.496 | 2.536 | không |
| 20 | 0.036 | 2.30 | 160.2 | 2.493 | 2.529 | không |
| 21 | 0.036 | 2.30 | 160.0 | 2.496 | 2.531 | không |
| 22 | 0.035 | 2.83 | 160.0 | 2.488 | 2.523 | không |
| 23 | 0.028 | 2.83 | 159.5 | 2.491 | 2.520 | không |

### A (nhánh) / B (main), chưa lọc

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 24 | -0.05 | -1.52..+1.12 | -4.51..+2.54 | 12/24 | 30.916 / 30.881 | 0 |
| render:Counters | 24 | +0.61 | -1.16..+1.94 | -2.93..+3.91 | 14/24 | 31.241 / 31.141 | 0 |
| render:Timings | 24 | -0.54 | -1.22..+1.11 | -6.62..+3.56 | 8/24 | 31.196 / 31.156 | 0 |
| render:GpuTimings | 24 | +0.21 | -1.14..+1.27 | -4.88..+2.83 | 13/24 | 28.884 / 28.933 | 0 |
| encode:Timings | 24 | +1.67 | -1.58..+4.44 | -9.08..+14.91 | 16/24 | 2.981 / 2.912 | 0 |
| encode:GpuTimings | 24 | -0.86 | -4.25..+3.62 | -10.21..+7.87 | 10/24 | 2.597 / 2.600 | 0 |
| vp:render:M0 | 24 | +1.23 | -0.09..+2.88 | -2.74..+6.11 | 17/24 | 5.962 / 5.900 | 0 |
| vp:render:M4 | 24 | +1.30 | +0.47..+1.78 | -3.47..+4.32 | 19/24 | 7.175 / 7.108 | 0 |
| vp:render:M15 | 24 | +1.00 | +0.29..+1.53 | -1.85..+3.11 | 19/24 | 11.139 / 11.043 | 0 |
| vp:render95:M0 | 24 | +0.50 | -1.24..+1.73 | -5.16..+3.69 | 14/24 | 7.280 / 7.233 | 0 |
| vp:render95:M4 | 24 | +0.50 | -0.07..+1.55 | -1.63..+2.58 | 18/24 | 9.037 / 9.007 | 0 |
| vp:render95:M15 | 24 | +0.60 | -0.51..+1.22 | -4.05..+2.70 | 17/24 | 13.723 / 13.688 | 0 |
| vp:encode:M0 | 24 | +0.63 | -0.63..+3.18 | -4.27..+7.89 | 14/24 | 0.080 / 0.079 | 0 |
| vp:encode:M4 | 24 | +1.19 | +0.00..+1.60 | -4.85..+2.82 | 17/24 | 0.128 / 0.126 | 0 |
| vp:encode:M15 | 24 | +0.62 | -0.05..+0.83 | -2.79..+2.94 | 16/24 | 0.243 / 0.242 | 0 |

### A (nhánh) / B (main), đã loại vòng nhiễm

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 12 | -0.65 | -1.72..+1.28 | -4.51..+2.54 | 5/12 | 30.697 / 30.881 | 12 |
| render:Counters | 17 | +0.81 | -1.15..+1.95 | -2.93..+3.91 | 11/17 | 31.346 / 31.174 | 7 |
| render:Timings | 12 | -0.68 | -1.68..-0.40 | -6.62..+3.56 | 2/12 | 30.920 / 31.342 | 12 |
| render:GpuTimings | 9 | +1.25 | +0.38..+1.47 | -2.25..+2.09 | 7/9 | 29.001 / 28.892 | 15 |
| encode:Timings | 2 | +0.90 | +0.48..+1.31 | +0.07..+1.72 | 2/2 | 2.836 / 2.811 | 22 |
| encode:GpuTimings | 1 | +7.87 | +7.87..+7.87 | +7.87..+7.87 | 1/1 | 2.776 / 2.574 | 23 |
| vp:render:M0 | 13 | +0.41 | -0.46..+1.63 | -2.72..+4.35 | 8/13 | 5.946 / 5.896 | 11 |
| vp:render:M4 | 9 | +1.65 | +1.27..+2.53 | -0.64..+3.96 | 8/9 | 7.161 / 7.053 | 15 |
| vp:render:M15 | 18 | +0.95 | +0.06..+1.38 | -1.85..+3.11 | 13/18 | 11.096 / 11.043 | 6 |
| vp:render95:M0 | 8 | +1.00 | +0.02..+1.84 | -1.24..+3.69 | 6/8 | 7.329 / 7.252 | 16 |
| vp:render95:M4 | 18 | +0.41 | -0.25..+1.50 | -1.63..+2.58 | 13/18 | 9.037 / 8.986 | 6 |
| vp:render95:M15 | 20 | +0.73 | -0.61..+1.48 | -4.05..+2.70 | 14/20 | 13.758 / 13.682 | 4 |
| vp:encode:M0 | 11 | +0.65 | +0.32..+3.85 | -0.64..+5.19 | 8/11 | 0.079 / 0.079 | 13 |
| vp:encode:M4 | 18 | +1.19 | +0.50..+1.90 | -0.78..+2.82 | 15/18 | 0.127 / 0.125 | 6 |
| vp:encode:M15 | 19 | +0.62 | +0.10..+0.83 | -0.41..+1.45 | 14/19 | 0.243 / 0.242 | 5 |

### A / A' (sàn nhiễu A/A), chưa lọc

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 24 | +0.05 | -1.14..+0.97 | -3.65..+6.08 | 12/24 | 30.916 / 30.898 | 0 |
| render:Counters | 24 | +0.29 | -1.22..+2.03 | -3.44..+4.65 | 14/24 | 31.241 / 31.313 | 0 |
| render:Timings | 24 | -0.61 | -1.97..+0.73 | -4.85..+4.22 | 10/24 | 31.196 / 31.421 | 0 |
| render:GpuTimings | 24 | -0.65 | -2.43..+1.29 | -4.18..+3.96 | 11/24 | 28.884 / 29.224 | 0 |
| encode:Timings | 24 | -1.34 | -4.74..+4.38 | -11.37..+9.67 | 11/24 | 2.981 / 3.005 | 0 |
| encode:GpuTimings | 24 | -2.61 | -4.65..+0.62 | -14.50..+17.39 | 6/24 | 2.597 / 2.641 | 0 |
| vp:render:M0 | 24 | +1.28 | +0.12..+2.43 | -2.06..+5.46 | 19/24 | 5.962 / 5.918 | 0 |
| vp:render:M4 | 24 | +0.74 | -0.00..+2.13 | -2.87..+4.81 | 18/24 | 7.175 / 7.121 | 0 |
| vp:render:M15 | 24 | +0.42 | -0.49..+1.56 | -1.92..+3.65 | 14/24 | 11.139 / 11.085 | 0 |
| vp:render95:M0 | 24 | +0.53 | -0.63..+1.83 | -4.52..+4.72 | 14/24 | 7.280 / 7.254 | 0 |
| vp:render95:M4 | 24 | +0.87 | -0.20..+1.45 | -2.22..+4.29 | 17/24 | 9.037 / 9.006 | 0 |
| vp:render95:M15 | 24 | +0.24 | -0.32..+0.74 | -1.25..+1.80 | 14/24 | 13.723 / 13.704 | 0 |
| vp:encode:M0 | 24 | +0.00 | -1.87..+2.08 | -3.11..+4.46 | 12/24 | 0.080 / 0.079 | 0 |
| vp:encode:M4 | 24 | +0.39 | -0.10..+0.89 | -2.71..+1.59 | 16/24 | 0.128 / 0.127 | 0 |
| vp:encode:M15 | 24 | -0.31 | -1.01..+0.26 | -1.42..+1.45 | 9/24 | 0.243 / 0.244 | 0 |

### A / A' (sàn nhiễu A/A), đã loại vòng nhiễm

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 12 | -0.23 | -1.61..+0.62 | -3.65..+0.91 | 6/12 | 30.767 / 30.992 | 12 |
| render:Counters | 16 | +0.23 | -1.51..+2.30 | -2.89..+4.46 | 9/16 | 31.308 / 31.367 | 8 |
| render:Timings | 15 | -0.35 | -2.41..+1.03 | -4.85..+4.22 | 7/15 | 30.997 / 31.229 | 9 |
| render:GpuTimings | 9 | -1.27 | -2.41..+0.52 | -3.42..+2.86 | 4/9 | 28.873 / 29.268 | 15 |
| encode:Timings | 1 | -5.84 | -5.84..-5.84 | -5.84..-5.84 | 0/1 | 3.008 / 3.195 | 23 |
| encode:GpuTimings | 1 | +4.34 | +4.34..+4.34 | +4.34..+4.34 | 1/1 | 2.610 / 2.502 | 23 |
| vp:render:M0 | 15 | +1.09 | -0.10..+1.88 | -2.06..+2.58 | 11/15 | 5.951 / 5.917 | 9 |
| vp:render:M4 | 7 | +1.01 | -0.77..+2.04 | -2.87..+2.22 | 4/7 | 7.161 / 7.089 | 17 |
| vp:render:M15 | 18 | +0.08 | -0.62..+1.26 | -1.92..+3.65 | 9/18 | 11.096 / 11.063 | 6 |
| vp:render95:M0 | 7 | +0.20 | -0.14..+1.02 | -1.21..+3.17 | 4/7 | 7.351 / 7.288 | 17 |
| vp:render95:M4 | 18 | +1.02 | -0.41..+1.46 | -2.22..+2.48 | 12/18 | 9.037 / 8.989 | 6 |
| vp:render95:M15 | 18 | +0.37 | -0.15..+1.02 | -1.25..+1.80 | 11/18 | 13.723 / 13.689 | 6 |
| vp:encode:M0 | 10 | -0.63 | -1.26..+1.92 | -2.50..+2.58 | 4/10 | 0.079 / 0.079 | 14 |
| vp:encode:M4 | 16 | +0.39 | -0.10..+0.89 | -2.71..+1.19 | 11/16 | 0.127 / 0.127 | 8 |
| vp:encode:M15 | 22 | -0.31 | -0.97..+0.21 | -1.42..+1.23 | 8/22 | 0.243 / 0.244 | 2 |

### Quy tắc 7.3 của lượt này (bảy số đo bị ràng buộc, chỉ vòng sạch)

| số đo | vòng sạch A/B | trung vị A/B % | vòng sạch A/A' | IQR A/A' % | max abs A/A' % | đủ phân giải |
|---|---:|---:|---:|---:|---:|---|
| render:Off | 12 | -0.65 | 12 | -1.61..+0.62 | 3.65 | có |
| render:Counters | 17 | +0.81 | 16 | -1.51..+2.30 | 4.46 | không |
| render:Timings | 12 | -0.68 | 15 | -2.41..+1.03 | 4.85 | không |
| render:GpuTimings | 9 | +1.25 | 9 | -2.41..+0.52 | 3.42 | không |
| vp:render:M0 | 13 | +0.41 | 15 | -0.10..+1.88 | 2.58 | có |
| vp:render:M4 | 9 | +1.65 | 7 | -0.77..+2.04 | 2.87 | không |
| vp:render:M15 | 18 | +0.95 | 18 | -0.62..+1.26 | 3.65 | có |

### Dòng `khung cuối` (mọi lần chạy)

- Off: `0 primitive, 0 lượt vẽ, 0 pass, 0 byte instance, 0 byte tải lên` ở A, A2, B
- Counters: `60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên` ở A, A2, B
- Timings: `60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên` ở A, A2, B
- GpuTimings: `60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên` ở A, A2, B
- M0: `400 primitive, 1 lượt vẽ, 1 pass, 25600 byte instance` ở A, A2, B
- M4: `524 primitive, 9 lượt vẽ, 5 pass, 33536 byte instance` ở A, A2, B
- M15: `865 primitive, 31 lượt vẽ, 16 pass, 55360 byte instance` ở A, A2, B

```text
FRAME_COUNTERS_SAME=1
```

## Kết luận theo WP-MSAA 7.3 (hai lượt)

| số đo | lượt 1: trung vị A/B % | lượt 1 đủ phân giải | lượt 2: trung vị A/B % | lượt 2 đủ phân giải | kết luận |
|---|---:|---|---:|---|---|
| render:Off | +0.63 | có | -0.65 | có | ĐẠT |
| render:Counters | +0.09 | không | +0.81 | không | CHƯA ĐỦ DỮ LIỆU |
| render:Timings | -0.27 | có | -0.68 | không | CHƯA ĐỦ DỮ LIỆU |
| render:GpuTimings | +0.12 | có | +1.25 | không | CHƯA ĐỦ DỮ LIỆU |
| vp:render:M0 | -0.01 | có | +0.41 | có | ĐẠT |
| vp:render:M4 | -0.08 | có | +1.65 | không | CHƯA ĐỦ DỮ LIỆU |
| vp:render:M15 | +0.40 | có | +0.95 | có | ĐẠT |

```text
VERDICT_KEY render:Off=ĐẠT
VERDICT_KEY render:Counters=CHƯA ĐỦ DỮ LIỆU
VERDICT_KEY render:Timings=CHƯA ĐỦ DỮ LIỆU
VERDICT_KEY render:GpuTimings=CHƯA ĐỦ DỮ LIỆU
VERDICT_KEY vp:render:M0=ĐẠT
VERDICT_KEY vp:render:M4=CHƯA ĐỦ DỮ LIỆU
VERDICT_KEY vp:render:M15=ĐẠT
VERDICT=CHƯA ĐỦ DỮ LIỆU
```

## Lượt `Auto` và kết luận một lượt (`path-b9-auto1`, `parse.py --verdict-one bench-auto1.log --rounds 24`)

24 vòng đủ 6 lần chạy (2 A, 2 B, 2 A2); vòng nhiễm: hai lần cùng loại chênh > 3 % (theo số đo) hoặc tải_ngoài >= 1.0 lõi (loadavg thô chỉ báo cáo)
Vòng tải_ngoài >= 1.0 (loại mọi số đo): 0/24

| vòng | tải_ngoài (lõi) | loadavg thô | Δt s | CPU bench (lõi) | busy (lõi) | loại vì tải |
|---:|---:|---:|---:|---:|---:|---|
| 0 | 0.034 | 3.05 | 161.1 | 2.483 | 2.517 | không |
| 1 | 0.033 | 3.05 | 159.8 | 2.491 | 2.523 | không |
| 2 | 0.039 | 2.44 | 160.7 | 2.491 | 2.530 | không |
| 3 | 0.033 | 2.44 | 160.2 | 2.488 | 2.521 | không |
| 4 | 0.031 | 1.95 | 160.9 | 2.487 | 2.518 | không |
| 5 | 0.031 | 2.29 | 160.8 | 2.490 | 2.521 | không |
| 6 | 0.038 | 2.65 | 159.9 | 2.493 | 2.531 | không |
| 7 | 0.029 | 2.81 | 160.8 | 2.490 | 2.518 | không |
| 8 | 0.034 | 2.81 | 160.5 | 2.487 | 2.521 | không |
| 9 | 0.032 | 2.56 | 160.3 | 2.490 | 2.522 | không |
| 10 | 0.027 | 2.64 | 160.4 | 2.484 | 2.510 | không |
| 11 | 0.033 | 2.64 | 161.1 | 2.486 | 2.519 | không |
| 12 | 0.036 | 2.62 | 160.9 | 2.489 | 2.525 | không |
| 13 | 0.033 | 2.75 | 160.4 | 2.490 | 2.523 | không |
| 14 | 0.033 | 2.78 | 160.2 | 2.494 | 2.527 | không |
| 15 | 0.039 | 2.87 | 160.1 | 2.490 | 2.529 | không |
| 16 | 0.029 | 2.87 | 159.4 | 2.488 | 2.517 | không |
| 17 | 0.034 | 2.76 | 160.1 | 2.488 | 2.522 | không |
| 18 | 0.032 | 2.93 | 160.4 | 2.488 | 2.520 | không |
| 19 | 0.027 | 2.93 | 159.3 | 2.493 | 2.520 | không |
| 20 | 0.030 | 2.81 | 162.6 | 2.475 | 2.505 | không |
| 21 | 0.037 | 2.81 | 160.5 | 2.490 | 2.527 | không |
| 22 | 0.036 | 3.13 | 160.6 | 2.484 | 2.521 | không |
| 23 | 0.034 | 3.13 | 161.9 | 2.481 | 2.515 | không |

### A (nhánh) / B (main), chưa lọc

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 24 | -0.77 | -1.51..+0.16 | -2.97..+7.15 | 7/24 | 30.872 / 31.130 | 0 |
| render:Counters | 24 | -0.80 | -1.59..+1.41 | -3.72..+3.59 | 9/24 | 31.621 / 31.551 | 0 |
| render:Timings | 24 | +0.07 | -1.85..+1.44 | -4.47..+7.70 | 13/24 | 31.477 / 31.555 | 0 |
| render:GpuTimings | 24 | -0.46 | -1.64..+2.35 | -5.84..+9.58 | 11/24 | 29.064 / 29.243 | 0 |
| encode:Timings | 24 | +4.75 | -1.87..+6.77 | -11.93..+13.31 | 16/24 | 3.048 / 2.948 | 0 |
| encode:GpuTimings | 24 | -0.20 | -1.27..+5.20 | -9.56..+13.02 | 11/24 | 2.667 / 2.632 | 0 |
| vp:render:M0 | 24 | -0.81 | -2.64..+0.30 | -4.36..+3.44 | 10/24 | 5.886 / 5.921 | 0 |
| vp:render:M4 | 24 | -0.32 | -1.74..+0.79 | -3.01..+3.61 | 11/24 | 7.075 / 7.106 | 0 |
| vp:render:M15 | 24 | -0.13 | -0.61..+0.83 | -3.58..+3.84 | 11/24 | 11.076 / 11.105 | 0 |
| vp:render95:M0 | 24 | -0.35 | -1.48..+1.21 | -3.29..+2.65 | 11/24 | 7.242 / 7.269 | 0 |
| vp:render95:M4 | 24 | -0.21 | -0.85..+0.86 | -2.58..+2.75 | 10/24 | 8.953 / 8.958 | 0 |
| vp:render95:M15 | 24 | -0.11 | -1.06..+0.57 | -2.57..+1.52 | 10/24 | 13.692 / 13.752 | 0 |
| vp:encode:M0 | 24 | +1.29 | -1.25..+3.23 | -4.97..+4.55 | 14/24 | 0.079 / 0.078 | 0 |
| vp:encode:M4 | 24 | +1.19 | +0.40..+1.61 | -0.79..+3.21 | 19/24 | 0.127 / 0.126 | 0 |
| vp:encode:M15 | 24 | +1.04 | +0.73..+1.77 | +0.00..+2.49 | 23/24 | 0.243 / 0.240 | 0 |

### A (nhánh) / B (main), đã loại vòng nhiễm

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 9 | -0.68 | -1.48..-0.20 | -2.07..+0.55 | 2/9 | 30.882 / 31.227 | 15 |
| render:Counters | 13 | -0.84 | -1.57..-0.19 | -3.72..+3.42 | 3/13 | 31.489 / 31.595 | 11 |
| render:Timings | 9 | +0.01 | -1.02..+1.21 | -2.59..+1.98 | 5/9 | 31.371 / 31.570 | 15 |
| render:GpuTimings | 11 | +0.27 | -1.15..+1.19 | -1.89..+3.55 | 6/11 | 29.108 / 29.215 | 13 |
| encode:Timings | 0 | — | — | — | — | — | 24 |
| encode:GpuTimings | 4 | -0.40 | -3.31..+0.48 | -9.56..+0.68 | 2/4 | 2.633 / 2.685 | 20 |
| vp:render:M0 | 12 | -0.81 | -3.05..+0.15 | -4.36..+3.14 | 5/12 | 5.895 / 5.942 | 12 |
| vp:render:M4 | 17 | -0.44 | -2.05..+0.67 | -3.01..+3.61 | 7/17 | 7.060 / 7.088 | 7 |
| vp:render:M15 | 15 | -0.14 | -0.57..+0.72 | -1.66..+2.59 | 6/15 | 11.072 / 11.030 | 9 |
| vp:render95:M0 | 15 | -0.45 | -1.25..+0.89 | -3.29..+1.75 | 7/15 | 7.269 / 7.267 | 9 |
| vp:render95:M4 | 22 | -0.29 | -0.92..+0.64 | -2.58..+1.81 | 8/22 | 8.949 / 8.958 | 2 |
| vp:render95:M15 | 22 | -0.11 | -1.09..+0.56 | -2.57..+1.52 | 9/22 | 13.686 / 13.745 | 2 |
| vp:encode:M0 | 11 | +3.18 | +1.28..+4.15 | -1.27..+4.55 | 9/11 | 0.081 / 0.078 | 13 |
| vp:encode:M4 | 21 | +0.80 | +0.40..+1.60 | -0.79..+3.21 | 16/21 | 0.127 / 0.126 | 3 |
| vp:encode:M15 | 22 | +1.04 | +0.52..+1.67 | +0.00..+2.49 | 21/22 | 0.243 / 0.240 | 2 |

### A / A' (sàn nhiễu A/A), chưa lọc

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 24 | -0.74 | -1.99..+0.84 | -4.11..+9.36 | 8/24 | 30.872 / 31.060 | 0 |
| render:Counters | 24 | -0.09 | -0.63..+0.81 | -3.59..+5.53 | 12/24 | 31.621 / 31.444 | 0 |
| render:Timings | 24 | -0.21 | -1.86..+0.84 | -4.30..+7.84 | 12/24 | 31.477 / 31.544 | 0 |
| render:GpuTimings | 24 | -0.15 | -1.78..+2.62 | -5.12..+8.98 | 12/24 | 29.064 / 29.218 | 0 |
| encode:Timings | 24 | +1.34 | -2.19..+6.18 | -6.07..+12.50 | 13/24 | 3.048 / 2.986 | 0 |
| encode:GpuTimings | 24 | +1.29 | -2.85..+5.60 | -9.69..+11.74 | 16/24 | 2.667 / 2.612 | 0 |
| vp:render:M0 | 24 | -0.08 | -1.47..+1.13 | -4.68..+2.71 | 11/24 | 5.886 / 5.917 | 0 |
| vp:render:M4 | 24 | -1.12 | -2.02..+0.82 | -3.67..+4.30 | 7/24 | 7.075 / 7.132 | 0 |
| vp:render:M15 | 24 | +0.08 | -0.52..+1.06 | -2.89..+2.83 | 12/24 | 11.076 / 11.082 | 0 |
| vp:render95:M0 | 24 | -0.07 | -0.90..+1.87 | -3.12..+3.27 | 11/24 | 7.242 / 7.216 | 0 |
| vp:render95:M4 | 24 | -0.13 | -0.65..+0.24 | -1.91..+3.13 | 11/24 | 8.953 / 8.969 | 0 |
| vp:render95:M15 | 24 | +0.19 | -0.28..+1.00 | -2.07..+1.72 | 14/24 | 13.692 / 13.678 | 0 |
| vp:encode:M0 | 24 | -0.31 | -1.87..+1.27 | -4.17..+3.25 | 9/24 | 0.079 / 0.080 | 0 |
| vp:encode:M4 | 24 | +0.00 | -0.79..+0.50 | -4.49..+1.59 | 10/24 | 0.127 / 0.127 | 0 |
| vp:encode:M15 | 24 | +0.10 | -0.67..+0.72 | -1.84..+1.46 | 12/24 | 0.243 / 0.244 | 0 |

### A / A' (sàn nhiễu A/A), đã loại vòng nhiễm

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 12 | -0.75 | -2.00..+1.41 | -3.11..+3.10 | 5/12 | 30.883 / 31.037 | 12 |
| render:Counters | 9 | -0.51 | -0.92..+0.34 | -1.88..+1.98 | 4/9 | 31.613 / 31.507 | 15 |
| render:Timings | 9 | -1.17 | -2.70..+0.04 | -2.92..+2.24 | 4/9 | 31.371 / 31.766 | 15 |
| render:GpuTimings | 9 | +0.98 | -0.95..+2.93 | -2.97..+3.53 | 6/9 | 29.235 / 28.996 | 15 |
| encode:Timings | 2 | -1.35 | -1.86..-0.84 | -2.36..-0.34 | 0/2 | 3.028 / 3.071 | 22 |
| encode:GpuTimings | 2 | +3.05 | +1.75..+4.34 | +0.46..+5.64 | 2/2 | 2.679 / 2.600 | 22 |
| vp:render:M0 | 12 | +0.02 | -0.62..+1.34 | -4.68..+2.52 | 6/12 | 5.900 / 5.917 | 12 |
| vp:render:M4 | 19 | -1.31 | -2.24..+0.16 | -3.67..+4.30 | 5/19 | 7.060 / 7.144 | 5 |
| vp:render:M15 | 15 | -0.03 | -0.52..+0.51 | -2.89..+1.66 | 6/15 | 11.072 / 11.059 | 9 |
| vp:render95:M0 | 8 | -0.13 | -1.37..+1.90 | -3.12..+2.57 | 4/8 | 7.310 / 7.300 | 16 |
| vp:render95:M4 | 19 | -0.14 | -0.55..+0.20 | -1.91..+1.87 | 8/19 | 8.946 / 8.963 | 5 |
| vp:render95:M15 | 19 | -0.02 | -0.45..+0.60 | -2.07..+1.50 | 9/19 | 13.669 / 13.694 | 5 |
| vp:encode:M0 | 14 | +0.63 | -1.75..+2.35 | -3.73..+3.25 | 8/14 | 0.080 / 0.080 | 10 |
| vp:encode:M4 | 19 | +0.00 | -0.59..+0.79 | -2.71..+1.59 | 9/19 | 0.127 / 0.126 | 5 |
| vp:encode:M15 | 21 | +0.00 | -0.61..+1.02 | -1.84..+1.46 | 10/21 | 0.243 / 0.243 | 3 |

### Quy tắc 7.3 của lượt này (bảy số đo bị ràng buộc, chỉ vòng sạch)

| số đo | vòng sạch A/B | trung vị A/B % | vòng sạch A/A' | IQR A/A' % | max abs A/A' % | đủ phân giải |
|---|---:|---:|---:|---:|---:|---|
| render:Off | 9 | -0.68 | 12 | -2.00..+1.41 | 3.11 | không |
| render:Counters | 13 | -0.84 | 9 | -0.92..+0.34 | 1.98 | có |
| render:Timings | 9 | +0.01 | 9 | -2.70..+0.04 | 2.92 | không |
| render:GpuTimings | 11 | +0.27 | 9 | -0.95..+2.93 | 3.53 | không |
| vp:render:M0 | 12 | -0.81 | 12 | -0.62..+1.34 | 4.68 | có |
| vp:render:M4 | 17 | -0.44 | 19 | -2.24..+0.16 | 4.30 | không |
| vp:render:M15 | 15 | -0.14 | 15 | -0.52..+0.51 | 2.89 | có |

### Dòng `khung cuối` (mọi lần chạy)

- Off: `0 primitive, 0 lượt vẽ, 0 pass, 0 byte instance, 0 byte tải lên` ở A, A2, B
- Counters: `60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên` ở A, A2, B
- Timings: `60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên` ở A, A2, B
- GpuTimings: `60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên` ở A, A2, B
- M0: `400 primitive, 1 lượt vẽ, 1 pass, 25600 byte instance` ở A, A2, B
- M4: `524 primitive, 9 lượt vẽ, 5 pass, 33536 byte instance` ở A, A2, B
- M15: `865 primitive, 31 lượt vẽ, 16 pass, 55360 byte instance` ở A, A2, B

```text
FRAME_COUNTERS_SAME=1
```

## Kết luận một lượt (lượt `Auto`, I-P1 về thời gian; đăng ký b9)

| số đo | trung vị A/B % | đủ phân giải | kết luận |
|---|---:|---|---|
| render:Off | -0.68 | không | CHƯA ĐỦ DỮ LIỆU |
| render:Counters | -0.84 | có | ĐẠT |
| render:Timings | +0.01 | không | CHƯA ĐỦ DỮ LIỆU |
| render:GpuTimings | +0.27 | không | CHƯA ĐỦ DỮ LIỆU |
| vp:render:M0 | -0.81 | có | ĐẠT |
| vp:render:M4 | -0.44 | không | CHƯA ĐỦ DỮ LIỆU |
| vp:render:M15 | -0.14 | có | ĐẠT |

```text
VERDICT_ONE_KEY render:Off=CHƯA ĐỦ DỮ LIỆU
VERDICT_ONE_KEY render:Counters=ĐẠT
VERDICT_ONE_KEY render:Timings=CHƯA ĐỦ DỮ LIỆU
VERDICT_ONE_KEY render:GpuTimings=CHƯA ĐỦ DỮ LIỆU
VERDICT_ONE_KEY vp:render:M0=ĐẠT
VERDICT_ONE_KEY vp:render:M4=CHƯA ĐỦ DỮ LIỆU
VERDICT_ONE_KEY vp:render:M15=ĐẠT
VERDICT_ONE=CHƯA ĐỦ DỮ LIỆU
```

## Hai lượt `path` (`path-b9-p1`, `path-b9-p2`; `parse.py --path-verdict bench-p1.log bench-p2.log --rounds 5`) — BỎ vì sai lệch thứ tự (b9 fix1)

Đầu ra của parser b9 (trước sửa), giữ nguyên văn. Hai lượt này không dùng cho kết luận: khối `miss` luôn chạy trước khối
`hit` ở mọi vòng (đăng ký: đảo theo vòng). Kết luận của chế độ `path`: mục "b9 fix1" ngay sau phần này.

## Lượt path 1: bench-p1.log

| vòng | tải_ngoài (lõi) | loadavg thô | Δt s | CPU bench (lõi) | busy (lõi) | loại vì tải |
|---:|---:|---:|---:|---:|---:|---|
| 0 | 0.047 | 3.53 | 166.6 | 3.080 | 3.127 | không |
| 1 | 0.047 | 4.17 | 166.7 | 3.081 | 3.128 | không |
| 2 | 0.046 | 4.17 | 166.6 | 3.084 | 3.130 | không |
| 3 | 0.046 | 3.75 | 167.4 | 3.078 | 3.125 | không |
| 4 | 0.045 | 3.87 | 167.9 | 3.074 | 3.119 | không |

Vòng sạch (tải_ngoài < 1.0): 5/5

### Khung có path, cache trúng (`hit`): CPU thêm mỗi đỉnh = (p50 `encode_ns` cảnh − p50 nền) / V

| cảnh | path | V (probe) | I (probe) | Δ byte instance | 12V+4I+32P (probe) | V đóng | khớp | Δencode ns/đỉnh | Δ(encode+upload) ns/đỉnh | Δrender ns/đỉnh | Δupload µs/khung | Δupload µs/MiB | Δbuffer |
|---|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| H1 | 100 | 6400 | 18600 | 154400 | 154400 | 6400 | có | 18.10 [17.66..19.57] | 23.06 [22.62..24.61] | 1437.24 [1368.01..1471.49] | 31.8 [31.5..32.5] | 215.8 [214.0..220.4] | 3 |
| H2 | 1 | 10000 | 21510 | 206072 | 206072 | 10000 | có | 7.04 [6.86..7.29] | 10.82 [10.66..11.14] | 639.52 [574.42..744.47] | 37.9 [37.7..38.6] | 193.0 [191.7..196.2] | 3 |
| H3 | 1 | 22754 | 61206 | 517904 | 517904 | - | có | 7.09 [6.95..7.21] | 10.31 [10.15..10.41] | 943.63 [899.29..997.98] | 73.2 [72.9..73.4] | 148.2 [147.6..148.5] | 3 |

### Trượt cache một path mỗi khung (`miss`): ns/đoạn = (p50 `encode_ns` miss − p50 hit) / số đoạn vẽ

| ca | đoạn vẽ | từ chối | Δencode ns/đoạn | Δrender ns/đoạn | probe `tessellate` ns/đoạn | probe units |
|---|---:|---|---:|---:|---:|---:|
| stroke1k | 1000 | không | 149.3 [141.8..153.1] | 605.6 [-203.4..741.8] | 125.8 [125.1..135.0] | 208200 |
| stroke10k | 10000 | không | 126.2 [125.9..128.0] | 282.0 [124.9..358.4] | 114.7 [114.0..115.3] | 2008200 |
| stroke100k | 99999 | có (U_PATH, D-2) | 26.3 [26.1..27.6] | 22.3 [22.1..24.5] | 23.4 [23.4..23.9] | 10008000 |

### `tessellate_ns` so với `tessellate_units` (probe, mọi ca; D-4: ns ≤ u)

| ca | đoạn | kết quả | units | u đầy đủ | ns trung vị | ns/u | ns/u lần chậm nhất | ns/đoạn |
|---|---:|---|---:|---:|---:|---:|---:|---:|
| poly-fill-1k-s1 | 1004 | ok | 1405957 | 1405957 | 1039902 [1036449..1110094] | 0.740 [0.737..0.790] | 0.938 | 1035.8 [1032.3..1105.7] |
| poly-miter-1k-s1 | 1001 | ok | 208200 | 208200 | 125832 [125130..134994] | 0.604 [0.601..0.648] | 0.959 | 125.7 [125.0..134.9] |
| poly-round-1k-s1 | 1001 | ok | 358500 | 358500 | 240696 [240236..256919] | 0.671 [0.670..0.717] | 0.840 | 240.5 [240.0..256.7] |
| poly-fill-10k-s1 | 10004 | err | 3269119 | 92679328 | 1726650 [1696449..1728828] | 0.528 [0.519..0.529] | 0.632 | 172.6 [169.6..172.8] |
| poly-miter-10k-s1 | 10001 | ok | 2008200 | 2008200 | 1146862 [1140143..1152904] | 0.571 [0.568..0.574] | 0.639 | 114.7 [114.0..115.3] |
| poly-round-10k-s1 | 10001 | ok | 3508500 | 3508500 | 2385529 [2371499..2388160] | 0.680 [0.676..0.681] | 0.762 | 238.5 [237.1..238.8] |
| poly-fill-100k-s1 | 100000 | err | 15607985 | 8752874333 | 8608161 [8552982..9033050] | 0.552 [0.548..0.579] | 0.773 | 86.1 [85.5..90.3] |
| poly-miter-100k-s1 | 100000 | err | 10008000 | 20008000 | 2341750 [2337941..2385500] | 0.234 [0.234..0.238] | 0.256 | 23.4 [23.4..23.9] |
| poly-round-100k-s1 | 100000 | err | 10008000 | - | 2337188 [2334009..2377055] | 0.234 [0.233..0.238] | 0.246 | 23.4 [23.3..23.8] |
| poly-fill-1k-s2 | 1004 | ok | 1405957 | 1405957 | 1036873 [1035055..1037989] | 0.737 [0.736..0.738] | 0.839 | 1032.7 [1030.9..1033.9] |
| poly-miter-1k-s2 | 1001 | ok | 208200 | 208200 | 125945 [125814..126341] | 0.605 [0.604..0.607] | 0.654 | 125.8 [125.7..126.2] |
| poly-round-1k-s2 | 1001 | ok | 418620 | 418620 | 313392 [313045..314537] | 0.749 [0.748..0.751] | 0.866 | 313.1 [312.7..314.2] |
| poly-fill-10k-s2 | 10004 | err | 3269119 | 92679328 | 1700106 [1697827..1730340] | 0.520 [0.519..0.529] | 0.731 | 169.9 [169.7..173.0] |
| poly-miter-10k-s2 | 10001 | ok | 2008200 | 2008200 | 1147594 [1144984..1362648] | 0.571 [0.570..0.679] | 0.817 | 114.7 [114.5..136.3] |
| poly-round-10k-s2 | 10001 | ok | 4108620 | 4108620 | 3092707 [3077836..3268220] | 0.753 [0.749..0.795] | 1.012 | 309.2 [307.8..326.8] |
| poly-fill-100k-s2 | 100000 | err | 15607985 | 8752874333 | 8530294 [8517499..8957886] | 0.547 [0.546..0.574] | 0.598 | 85.3 [85.2..89.6] |
| poly-miter-100k-s2 | 100000 | err | 10008000 | 20008000 | 2310391 [2305390..2388829] | 0.231 [0.230..0.239] | 0.264 | 23.1 [23.1..23.9] |
| poly-round-100k-s2 | 100000 | err | 10008000 | - | 2303923 [2301000..2378279] | 0.230 [0.230..0.238] | 0.249 | 23.0 [23.0..23.8] |
| bez-fill-1k-s1 | 1004 | err | 8843619 | 68770982 | 4438531 [4435901..4459490] | 0.502 [0.502..0.504] | 0.531 | 4420.8 [4418.2..4441.7] |
| bez-miter-1k-s1 | 1001 | ok | 5213200 | 5213200 | 3688611 [3681785..3717188] | 0.708 [0.706..0.713] | 0.780 | 3684.9 [3678.1..3713.5] |
| bez-round-1k-s1 | 1001 | ok | 5813500 | 5813500 | 3901599 [3896853..3907748] | 0.671 [0.670..0.672] | 0.747 | 3897.7 [3893.0..3903.8] |
| bez-fill-10k-s1 | 10004 | err | 1508600 | - | 716866 [716346..719407] | 0.475 [0.475..0.477] | 0.512 | 71.7 [71.6..71.9] |
| bez-miter-10k-s1 | 10001 | err | 1008100 | - | 716896 [716539..719504] | 0.711 [0.711..0.714] | 0.755 | 71.7 [71.6..71.9] |
| bez-round-10k-s1 | 10001 | err | 1008100 | - | 716890 [716291..719133] | 0.711 [0.711..0.713] | 0.815 | 71.7 [71.6..71.9] |
| bez-fill-1k-s2 | 1004 | err | 12401549 | 96872918 | 6273261 [6264482..6309485] | 0.506 [0.505..0.509] | 0.551 | 6248.3 [6239.5..6284.3] |
| bez-miter-1k-s2 | 1001 | ok | 7306100 | 7306100 | 5044656 [5040310..5049134] | 0.690 [0.690..0.691] | 0.917 | 5039.6 [5035.3..5044.1] |
| bez-round-1k-s2 | 1001 | ok | 8146520 | 8146520 | 5341623 [5338443..5351815] | 0.656 [0.655..0.657] | 0.732 | 5336.3 [5333.1..5346.5] |
| bez-fill-10k-s2 | 10004 | err | 1508600 | - | 765465 [764297..770071] | 0.507 [0.507..0.510] | 0.548 | 76.5 [76.4..77.0] |
| bez-miter-10k-s2 | 10001 | err | 1008100 | - | 765817 [764208..770664] | 0.760 [0.758..0.764] | 0.850 | 76.6 [76.4..77.1] |
| bez-round-10k-s2 | 10001 | err | 1008100 | - | 765765 [764275..769568] | 0.760 [0.758..0.763] | 0.933 | 76.6 [76.4..76.9] |

### Chi phí đếm `A` (`Prepared::sweep_activity`) mỗi bước, so với `ACTIVITY_COUNT` = 170

| ca | bước | A | ns/bước |
|---|---:|---:|---:|
| poly-fill-1k-s1 | 1003 | 121454 | 60.1 [60.1..63.9] |
| poly-fill-10k-s1 | 10003 | 12458507 | 93.9 [93.8..94.3] |
| poly-fill-100k-s1 | 99999 | 1242609534 | 121.1 [121.0..122.6] |
| poly-fill-1k-s2 | 1003 | 121454 | 60.1 [60.1..60.2] |
| poly-fill-10k-s2 | 10003 | 12458507 | 94.0 [93.8..94.0] |
| poly-fill-100k-s2 | 99999 | 1242609534 | 121.4 [121.0..121.8] |
| bez-fill-1k-s1 | 51053 | 6956529 | 84.3 [84.2..92.2] |
| bez-fill-10k-s1 | 296116 | 267146087 | 115.4 [114.5..124.9] |
| bez-fill-1k-s2 | 71982 | 9805047 | 85.2 [85.2..85.3] |
| bez-fill-10k-s2 | 416751 | 375618326 | 127.0 [126.3..128.5] |
| ring-1000-s1 | 1000 | 552 | 60.8 [60.7..60.9] |
| ring-10000-s1 | 10000 | 5016 | 89.7 [89.7..89.8] |
| ring-99999-s1 | 99999 | 99704 | 112.4 [112.4..113.0] |

### Nhiều path trượt cache cùng khung (`burst`, đợt đo; B1..B3 headless, ngân sách cửa sổ; B4 offscreen)

| kịch bản | path | khung tới hết hàng | app tự xin | Σ hoãn | Σ bỏ | `frame_ns` lớn nhất ms | `encode_ns` lớn nhất ms | `upload_ns` lớn nhất ms | probe: khung | công lớn nhất | cận I-P9 | vượt |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| B1 | 100 | 50 | 0 | 2450 | 0 | 72.21 [70.06..74.88] | 8.29 [7.53..8.87] | 0.66 [0.64..0.81] | 50 | 3997826 | 6996980 | 0 |
| B2 | 100 | 6 | 0 | 215 | 0 | 192.90 [180.58..203.83] | 8.78 [8.51..11.25] | 1.75 [1.57..1.87] | 6 | 3955800 | 4416400 | 0 |
| B3 | 100 | 100 | 0 | 4950 | 0 | 917.24 [905.61..925.63] | 85.49 [83.37..90.79] | 49.11 [48.05..52.34] | 100 | 3989400 | 8947700 | 0 |
| B4 | 10 | — (phần `reject`) | — | — | — | — | — | — | 1 | 749300 | 36000000 | 0 |

`reject` (B4, offscreen, mỗi khung 10 path mới): 60 khung, khung lỗi 60, path bị bỏ 600, mọi path bị bỏ ở mọi khung: có; p50 `encode_ns` ms 0.556 [0.552..0.568]; p50 `render` ms 0.602 [0.595..0.648].

### Kết luận một lượt (quy tắc đăng ký b9)

| hàng | ngưỡng | kết luận |
|---|---|---|
| hit_cpu_per_vertex | ≤ 100 ns/đỉnh (0,1 µs), mọi cảnh H1..H3 | ĐẠT |
| miss_stroke_per_segment | ≤ 2.000 ns/đoạn, mọi ca không bị từ chối | ĐẠT |
| ns_le_u | ns/u ≤ 1, mọi ca | ĐẠT |
| acount | ≤ 170 ns/bước, mọi ca | ĐẠT |
| ip9 | công mỗi khung ≤ ngân sách + hai path (tất định) | ĐẠT |
| ip11_frames | khung tới hết hàng ≤ số path, app tự xin = 0 (tất định) | ĐẠT |

```text
PATH_VERDICT_KEY hit_cpu_per_vertex=ĐẠT
PATH_VERDICT_KEY miss_stroke_per_segment=ĐẠT
PATH_VERDICT_KEY ns_le_u=ĐẠT
PATH_VERDICT_KEY acount=ĐẠT
PATH_VERDICT_KEY ip9=ĐẠT
PATH_VERDICT_KEY ip11_frames=ĐẠT
PATH_DETERMINISTIC_SAME=1
```

## Lượt path 2: bench-p2.log

| vòng | tải_ngoài (lõi) | loadavg thô | Δt s | CPU bench (lõi) | busy (lõi) | loại vì tải |
|---:|---:|---:|---:|---:|---:|---|
| 0 | 0.046 | 3.42 | 166.9 | 3.072 | 3.117 | không |
| 1 | 0.046 | 3.98 | 169.8 | 3.047 | 3.093 | không |
| 2 | 0.048 | 3.98 | 166.4 | 3.083 | 3.131 | không |
| 3 | 0.050 | 3.41 | 169.5 | 3.052 | 3.102 | không |
| 4 | 0.049 | 3.00 | 166.5 | 3.087 | 3.135 | không |

Vòng sạch (tải_ngoài < 1.0): 5/5

### Khung có path, cache trúng (`hit`): CPU thêm mỗi đỉnh = (p50 `encode_ns` cảnh − p50 nền) / V

| cảnh | path | V (probe) | I (probe) | Δ byte instance | 12V+4I+32P (probe) | V đóng | khớp | Δencode ns/đỉnh | Δ(encode+upload) ns/đỉnh | Δrender ns/đỉnh | Δupload µs/khung | Δupload µs/MiB | Δbuffer |
|---|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| H1 | 100 | 6400 | 18600 | 154400 | 154400 | 6400 | có | 18.63 [17.82..19.33] | 23.55 [22.76..24.42] | 1423.89 [1336.25..1492.17] | 31.7 [31.4..33.4] | 215.0 [213.3..226.9] | 3 |
| H2 | 1 | 10000 | 21510 | 206072 | 206072 | 10000 | có | 6.84 [6.74..7.00] | 10.60 [10.54..10.81] | 678.32 [603.88..732.82] | 38.0 [37.5..38.1] | 193.4 [190.9..194.0] | 3 |
| H3 | 1 | 22754 | 61206 | 517904 | 517904 | - | có | 7.15 [7.00..7.17] | 10.32 [10.21..10.38] | 895.44 [888.05..978.45] | 73.1 [72.1..73.5] | 147.9 [145.9..148.9] | 3 |

### Trượt cache một path mỗi khung (`miss`): ns/đoạn = (p50 `encode_ns` miss − p50 hit) / số đoạn vẽ

| ca | đoạn vẽ | từ chối | Δencode ns/đoạn | Δrender ns/đoạn | probe `tessellate` ns/đoạn | probe units |
|---|---:|---|---:|---:|---:|---:|
| stroke1k | 1000 | không | 142.5 [141.7..150.6] | 278.6 [-267.1..556.8] | 125.2 [125.0..133.0] | 208200 |
| stroke10k | 10000 | không | 125.9 [125.2..126.8] | 255.5 [139.0..284.1] | 115.1 [114.0..128.8] | 2008200 |
| stroke100k | 99999 | có (U_PATH, D-2) | 25.9 [22.4..27.5] | 22.5 [18.7..24.1] | 23.4 [23.4..23.9] | 10008000 |

### `tessellate_ns` so với `tessellate_units` (probe, mọi ca; D-4: ns ≤ u)

| ca | đoạn | kết quả | units | u đầy đủ | ns trung vị | ns/u | ns/u lần chậm nhất | ns/đoạn |
|---|---:|---|---:|---:|---:|---:|---:|---:|
| poly-fill-1k-s1 | 1004 | ok | 1405957 | 1405957 | 1040049 [1033390..1145481] | 0.740 [0.735..0.815] | 0.928 | 1035.9 [1029.3..1140.9] |
| poly-miter-1k-s1 | 1001 | ok | 208200 | 208200 | 125210 [125009..132954] | 0.601 [0.600..0.639] | 0.931 | 125.1 [124.9..132.8] |
| poly-round-1k-s1 | 1001 | ok | 358500 | 358500 | 240189 [239448..255180] | 0.670 [0.668..0.712] | 0.929 | 239.9 [239.2..254.9] |
| poly-fill-10k-s1 | 10004 | err | 3269119 | 92679328 | 1731109 [1693818..1841148] | 0.530 [0.518..0.563] | 0.719 | 173.0 [169.3..184.0] |
| poly-miter-10k-s1 | 10001 | ok | 2008200 | 2008200 | 1150706 [1140192..1287502] | 0.573 [0.568..0.641] | 0.834 | 115.1 [114.0..128.7] |
| poly-round-10k-s1 | 10001 | ok | 3508500 | 3508500 | 2467706 [2376387..2688596] | 0.703 [0.677..0.766] | 0.979 | 246.7 [237.6..268.8] |
| poly-fill-100k-s1 | 100000 | err | 15607985 | 8752874333 | 8760544 [8557426..9287856] | 0.561 [0.548..0.595] | 0.773 | 87.6 [85.6..92.9] |
| poly-miter-100k-s1 | 100000 | err | 10008000 | 20008000 | 2340371 [2335752..2387184] | 0.234 [0.233..0.239] | 0.302 | 23.4 [23.4..23.9] |
| poly-round-100k-s1 | 100000 | err | 10008000 | - | 2339500 [2333811..2430040] | 0.234 [0.233..0.243] | 0.313 | 23.4 [23.3..24.3] |
| poly-fill-1k-s2 | 1004 | ok | 1405957 | 1405957 | 1037759 [1035246..1041457] | 0.738 [0.736..0.741] | 0.806 | 1033.6 [1031.1..1037.3] |
| poly-miter-1k-s2 | 1001 | ok | 208200 | 208200 | 125891 [125120..126091] | 0.605 [0.601..0.606] | 0.783 | 125.8 [125.0..126.0] |
| poly-round-1k-s2 | 1001 | ok | 418620 | 418620 | 313241 [313170..313568] | 0.748 [0.748..0.749] | 0.972 | 312.9 [312.9..313.3] |
| poly-fill-10k-s2 | 10004 | err | 3269119 | 92679328 | 1700070 [1695233..1728031] | 0.520 [0.519..0.529] | 0.605 | 169.9 [169.5..172.7] |
| poly-miter-10k-s2 | 10001 | ok | 2008200 | 2008200 | 1146378 [1142640..1153977] | 0.571 [0.569..0.575] | 0.636 | 114.6 [114.3..115.4] |
| poly-round-10k-s2 | 10001 | ok | 4108620 | 4108620 | 3080078 [3078510..3089146] | 0.750 [0.749..0.752] | 0.814 | 308.0 [307.8..308.9] |
| poly-fill-100k-s2 | 100000 | err | 15607985 | 8752874333 | 8549162 [8523857..8951954] | 0.548 [0.546..0.574] | 0.694 | 85.5 [85.2..89.5] |
| poly-miter-100k-s2 | 100000 | err | 10008000 | 20008000 | 2335185 [2300032..2392776] | 0.233 [0.230..0.239] | 0.295 | 23.4 [23.0..23.9] |
| poly-round-100k-s2 | 100000 | err | 10008000 | - | 2301312 [2298965..2378661] | 0.230 [0.230..0.238] | 0.253 | 23.0 [23.0..23.8] |
| bez-fill-1k-s1 | 1004 | err | 8843619 | 68770982 | 4447771 [4433858..4607024] | 0.503 [0.501..0.521] | 0.623 | 4430.1 [4416.2..4588.7] |
| bez-miter-1k-s1 | 1001 | ok | 5213200 | 5213200 | 3686317 [3683370..3726442] | 0.707 [0.707..0.715] | 0.795 | 3682.6 [3679.7..3722.7] |
| bez-round-1k-s1 | 1001 | ok | 5813500 | 5813500 | 3900083 [3897257..3909325] | 0.671 [0.670..0.672] | 0.733 | 3896.2 [3893.4..3905.4] |
| bez-fill-10k-s1 | 10004 | err | 1508600 | - | 717044 [715554..719160] | 0.475 [0.474..0.477] | 0.616 | 71.7 [71.5..71.9] |
| bez-miter-10k-s1 | 10001 | err | 1008100 | - | 717180 [715847..718936] | 0.711 [0.710..0.713] | 0.846 | 71.7 [71.6..71.9] |
| bez-round-10k-s1 | 10001 | err | 1008100 | - | 716859 [715717..718877] | 0.711 [0.710..0.713] | 0.799 | 71.7 [71.6..71.9] |
| bez-fill-1k-s2 | 1004 | err | 12401549 | 96872918 | 6271813 [6268427..6542647] | 0.506 [0.505..0.528] | 0.689 | 6246.8 [6243.5..6516.6] |
| bez-miter-1k-s2 | 1001 | ok | 7306100 | 7306100 | 5042682 [5041181..5208431] | 0.690 [0.690..0.713] | 0.887 | 5037.6 [5036.1..5203.2] |
| bez-round-1k-s2 | 1001 | ok | 8146520 | 8146520 | 5350613 [5343660..5436521] | 0.657 [0.656..0.667] | 0.729 | 5345.3 [5338.3..5431.1] |
| bez-fill-10k-s2 | 10004 | err | 1508600 | - | 764753 [764455..766678] | 0.507 [0.507..0.508] | 0.578 | 76.4 [76.4..76.6] |
| bez-miter-10k-s2 | 10001 | err | 1008100 | - | 764836 [764776..766862] | 0.759 [0.759..0.761] | 0.885 | 76.5 [76.5..76.7] |
| bez-round-10k-s2 | 10001 | err | 1008100 | - | 764641 [764227..766988] | 0.758 [0.758..0.761] | 0.894 | 76.5 [76.4..76.7] |

### Chi phí đếm `A` (`Prepared::sweep_activity`) mỗi bước, so với `ACTIVITY_COUNT` = 170

| ca | bước | A | ns/bước |
|---|---:|---:|---:|
| poly-fill-1k-s1 | 1003 | 121454 | 60.1 [60.1..60.3] |
| poly-fill-10k-s1 | 10003 | 12458507 | 94.0 [93.9..94.0] |
| poly-fill-100k-s1 | 99999 | 1242609534 | 121.7 [120.8..122.1] |
| poly-fill-1k-s2 | 1003 | 121454 | 60.1 [60.1..60.1] |
| poly-fill-10k-s2 | 10003 | 12458507 | 94.0 [93.9..94.0] |
| poly-fill-100k-s2 | 99999 | 1242609534 | 121.5 [121.0..123.1] |
| bez-fill-1k-s1 | 51053 | 6956529 | 84.3 [84.2..85.1] |
| bez-fill-10k-s1 | 296116 | 267146087 | 115.5 [114.6..115.7] |
| bez-fill-1k-s2 | 71982 | 9805047 | 85.2 [85.2..85.4] |
| bez-fill-10k-s2 | 416751 | 375618326 | 127.2 [126.5..127.7] |
| ring-1000-s1 | 1000 | 552 | 60.9 [60.8..60.9] |
| ring-10000-s1 | 10000 | 5016 | 89.7 [89.7..89.8] |
| ring-99999-s1 | 99999 | 99704 | 112.5 [112.4..113.0] |

### Nhiều path trượt cache cùng khung (`burst`, đợt đo; B1..B3 headless, ngân sách cửa sổ; B4 offscreen)

| kịch bản | path | khung tới hết hàng | app tự xin | Σ hoãn | Σ bỏ | `frame_ns` lớn nhất ms | `encode_ns` lớn nhất ms | `upload_ns` lớn nhất ms | probe: khung | công lớn nhất | cận I-P9 | vượt |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| B1 | 100 | 50 | 0 | 2450 | 0 | 72.84 [71.34..76.99] | 8.86 [8.66..9.27] | 0.72 [0.70..0.79] | 50 | 3997826 | 6996980 | 0 |
| B2 | 100 | 6 | 0 | 215 | 0 | 181.78 [158.84..187.66] | 8.72 [7.16..13.63] | 1.51 [1.32..1.91] | 6 | 3955800 | 4416400 | 0 |
| B3 | 100 | 100 | 0 | 4950 | 0 | 906.37 [892.85..925.77] | 90.57 [83.29..111.19] | 47.49 [47.33..51.95] | 100 | 3989400 | 8947700 | 0 |
| B4 | 10 | — (phần `reject`) | — | — | — | — | — | — | 1 | 749300 | 36000000 | 0 |

`reject` (B4, offscreen, mỗi khung 10 path mới): 60 khung, khung lỗi 60, path bị bỏ 600, mọi path bị bỏ ở mọi khung: có; p50 `encode_ns` ms 0.566 [0.549..0.572]; p50 `render` ms 0.598 [0.590..0.615].

### Kết luận một lượt (quy tắc đăng ký b9)

| hàng | ngưỡng | kết luận |
|---|---|---|
| hit_cpu_per_vertex | ≤ 100 ns/đỉnh (0,1 µs), mọi cảnh H1..H3 | ĐẠT |
| miss_stroke_per_segment | ≤ 2.000 ns/đoạn, mọi ca không bị từ chối | ĐẠT |
| ns_le_u | ns/u ≤ 1, mọi ca | ĐẠT |
| acount | ≤ 170 ns/bước, mọi ca | ĐẠT |
| ip9 | công mỗi khung ≤ ngân sách + hai path (tất định) | ĐẠT |
| ip11_frames | khung tới hết hàng ≤ số path, app tự xin = 0 (tất định) | ĐẠT |

```text
PATH_VERDICT_KEY hit_cpu_per_vertex=ĐẠT
PATH_VERDICT_KEY miss_stroke_per_segment=ĐẠT
PATH_VERDICT_KEY ns_le_u=ĐẠT
PATH_VERDICT_KEY acount=ĐẠT
PATH_VERDICT_KEY ip9=ĐẠT
PATH_VERDICT_KEY ip11_frames=ĐẠT
PATH_DETERMINISTIC_SAME=1
```

## Kết luận hai lượt `path` (đăng ký b9)

| hàng | lượt 1 | lượt 2 | kết luận |
|---|---|---|---|
| hit_cpu_per_vertex | ĐẠT | ĐẠT | ĐẠT |
| miss_stroke_per_segment | ĐẠT | ĐẠT | ĐẠT |
| ns_le_u | ĐẠT | ĐẠT | ĐẠT |
| acount | ĐẠT | ĐẠT | ĐẠT |
| ip9 | ĐẠT | ĐẠT | ĐẠT |
| ip11_frames | ĐẠT | ĐẠT | ĐẠT |

```text
PATH_VERDICT hit_cpu_per_vertex=ĐẠT
PATH_VERDICT miss_stroke_per_segment=ĐẠT
PATH_VERDICT ns_le_u=ĐẠT
PATH_VERDICT acount=ĐẠT
PATH_VERDICT ip9=ĐẠT
PATH_VERDICT ip11_frames=ĐẠT
```

## b9 fix1 (2026-12-20): hai lượt `path` đo lại (`path-b9-pfix1`, `path-b9-pfix2`)

Sau vòng sửa Codex `pathb9-r1` (mục 10 của `WP-PATH.md`, b9 fix1). Cùng quy tắc 7.1, không đổi ngưỡng hay quy tắc kết
luận; kit sửa: thứ tự khối `miss`/`hit` và thứ tự cảnh `hit` đổi theo vòng ngoài (`--first-round`), lỗi `Budget` đếm
riêng, probe dừng (test đỏ) khi `render` lỗi ngoài dự kiến hay I-P9 không hội tụ trong 1.000 khung, probe `tess` chỉ đo
lời gọi, parser kiểm đủ khoá, mẫu, trường và tính nhất quán theo bảng ở đầu phần `path` của `parse.py`.

- **Cây**: `bash changes/WP-PATH-perf/prepare.sh path <thư mục> 9e3c9eb0fc1b8178fc10ccb88e52196b19bbdb85` ở HEAD `e4c994d`
  (kit `ff68ee1`, `f84157a`, `5de6825`, `6dae9b9`, `7fb3048`; mã sản phẩm giống `9e3c9eb`, `git diff --quiet` trong
  `prepare.sh`); probe chép từ cây đã giải nén. `.bench/commits`: `A 9e3c9eb…`, `HEAD`/`tools` `e4c994d202086b0f798bc4f7f56e5aae105cefc6`.
- **SHA-256**: `frame_report` release
  `e62d088c9f163bf2b3f4f7bdeb1383c7b646cc1ec8804857ec76213faa22aec0` ở cả hai lượt (và ở lượt thử kit 2); bản test
  release của lib (gồm probe) pfix1 `22c02c6c9e9d280a4e5ac7e62ba90999a6dfc0fa098ccaef19195d5e9b148b30`, pfix2
  `e55d00df92acbe30296779137c652e0e00c3769fcf5762ee7eb45cd79e9fdaa7` (khác nhau vì đường dẫn cây nhúng vào bản test, như
  P1/P2 của b9).
- Mỗi vòng `frame_report path --software --rounds 1 --first-round <vòng> --frames 60` rồi bản test release `perf_probe
  --nocapture --test-threads=1` (`MACON_REQUIRE_GPU=1`); `taskset` lõi 24–27 (`nproc` 28), `LP_NUM_THREADS=4`, llvmpipe.

| Lượt | Lệnh (`remote-check.sh`, tên) | Bắt đầu | loadavg đầu / cuối | `tải_ngoài` lớn nhất | Kết quả |
|---|---|---|---|---|---|
| thử kit 1 (không dùng số) | clippy cây, `rustfmt --check` probe, `MODE=path ROUNDS=2` (`path-b9f1-dry1`), cây ở `6dae9b9` | — | — | — | `REMOTE_EXIT=1`: `rustfmt --check` báo một dòng chưa định dạng ở `probe_tess.rs` (có từ b9); sửa ở `7fb3048` |
| thử kit 2 (không dùng số) | như trên (`path-b9f1-dry2`), cây ở `7fb3048` | 17:25 | 0,26 / 3,25 | — | clippy cây `-D warnings` sạch, `rustfmt --check` sạch, `PARSE_RC=0`, `REMOTE_EXIT=0`; 2 vòng ⇒ hàng thời gian CHƯA ĐỦ DỮ LIỆU như dự kiến; `OTHERS=1` là chính dòng lệnh ssh của lượt (chứa `cargo clippy`) |
| `path` pfix1 | `MODE=path bash changes/WP-PATH-perf/run.sh` (`path-b9-pfix1`) | 17:36 | 0,22 / 3,64 | 0,051 | `OTHERS_START=0`, `OTHERS_END=0`, `LOAD_WAIT=ok`, `PARSE_RC=0`, `RUN_DONE status=0`, `REMOTE_EXIT=0` |
| `path` pfix2 | `MODE=path bash changes/WP-PATH-perf/run.sh` (`path-b9-pfix2`) | 18:00 | 0,24 / 3,52 | 0,049 | `OTHERS_START=0`, `OTHERS_END=0`, `LOAD_WAIT=ok`, `PARSE_RC=0`, `RUN_DONE status=0`, `REMOTE_EXIT=0` |

Không lượt nào có tải ngoài (mọi vòng `tải_ngoài` < 0,06 lõi), không lượt nào bỏ. Hai lượt chạy nối tiếp, không lệnh cargo
nào khác của vòng này trên home1 trong lúc đo. Log bench tách từ đầu ra từng lượt (từ dòng `CLK_TCK` tới trước
`BENCH_RC=`); `parse.py --path` tính lại cục bộ giống từng dòng đầu ra trên home1 (`diff --strip-trailing-cr`).

### Đầu ra `parse.py --path-verdict bench-pfix1.log bench-pfix2.log --rounds 5` (mã 0)

## Lượt path 1: bench-pfix1.log

| vòng | tải_ngoài (lõi) | loadavg thô | Δt s | CPU bench (lõi) | busy (lõi) | loại vì tải |
|---:|---:|---:|---:|---:|---:|---|
| 0 | 0.050 | 3.22 | 167.5 | 3.076 | 3.125 | không |
| 1 | 0.043 | 3.22 | 167.0 | 3.080 | 3.123 | không |
| 2 | 0.049 | 3.63 | 167.1 | 3.076 | 3.125 | không |
| 3 | 0.045 | 3.65 | 167.1 | 3.076 | 3.121 | không |
| 4 | 0.051 | 3.65 | 167.0 | 3.088 | 3.140 | không |

Vòng sạch (tải_ngoài < 1.0): 5/5

### Khung có path, cache trúng (`hit`): CPU thêm mỗi đỉnh = (p50 `encode_ns` cảnh − p50 nền) / V

| cảnh | path | V (probe) | I (probe) | Δ byte instance | 12V+4I+32P (probe) | V đóng | khớp | mẫu | Δencode ns/đỉnh | Δ(encode+upload) ns/đỉnh | Δrender ns/đỉnh | Δupload µs/khung | Δupload µs/MiB | Δbuffer |
|---|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|
| H1 | 100 | 6400 | 18600 | 154400 | 154400 | 6400 | có | 5 | 18.08 [17.25..19.88] | 23.14 [22.20..24.84] | 1454.05 [1335.50..1507.49] | 31.7 [31.7..32.4] | 215.5 [215.1..219.7] | 3 |
| H2 | 1 | 10000 | 21510 | 206072 | 206072 | 10000 | có | 5 | 7.08 [6.97..7.32] | 10.90 [10.83..11.19] | 650.50 [633.90..758.64] | 38.4 [37.7..38.7] | 195.3 [191.9..196.9] | 3 |
| H3 | 1 | 22754 | 61206 | 517904 | 517904 | - | có | 5 | 7.15 [7.01..7.17] | 10.37 [10.24..10.42] | 885.57 [875.36..920.81] | 73.6 [73.2..73.8] | 149.0 [148.3..149.5] | 3 |

### Trượt cache một path mỗi khung (`miss`): ns/đoạn = (p50 `encode_ns` miss − p50 hit) / số đoạn vẽ

| ca | đoạn vẽ | từ chối | vòng không hợp lệ | mẫu Δ / probe | Δencode ns/đoạn | Δrender ns/đoạn | probe `tessellate` ns/đoạn | probe units | trạng thái Δ / probe |
|---|---:|---|---|---:|---:|---:|---:|---:|---|
| stroke1k | 1000 | không | — | 5 / 5 | 143.0 [141.8..152.9] | 349.5 [-471.9..567.8] | 125.9 [125.8..126.3] | 208200 | ĐẠT / ĐẠT |
| stroke10k | 10000 | không | — | 5 / 5 | 126.8 [125.1..129.8] | 219.9 [-0.4..335.9] | 114.8 [114.2..115.0] | 2008200 | ĐẠT / ĐẠT |
| stroke100k | 99999 | có (U_PATH, D-2) | — | 0 / 0 | — | — | — | 10008000 | không áp dụng / — |

### `tessellate_ns` so với `tessellate_units` (probe, mọi ca; D-4: ns ≤ u)

| ca | đoạn | kết quả | units | u đầy đủ | mẫu | ns trung vị | ns/u | ns/u lần chậm nhất | ns/đoạn | trạng thái |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---|
| poly-fill-1k-s1 | 1004 | ok | 1405957 | 1405957 | 5 | 1034995 [1030159..1052346] | 0.736 [0.733..0.748] | 0.967 | 1030.9 [1026.1..1048.2] | ĐẠT |
| poly-miter-1k-s1 | 1001 | ok | 208200 | 208200 | 5 | 125906 [125800..126273] | 0.605 [0.604..0.606] | 0.881 | 125.8 [125.7..126.1] | ĐẠT |
| poly-round-1k-s1 | 1001 | ok | 358500 | 358500 | 5 | 240798 [240571..241563] | 0.672 [0.671..0.674] | 0.870 | 240.6 [240.3..241.3] | ĐẠT |
| poly-fill-10k-s1 | 10004 | err | 3269119 | 92679328 | 5 | 1703773 [1670231..1707005] | 0.521 [0.511..0.522] | 0.589 | 170.3 [167.0..170.6] | ĐẠT |
| poly-miter-10k-s1 | 10001 | ok | 2008200 | 2008200 | 5 | 1148444 [1141519..1149974] | 0.572 [0.568..0.573] | 0.640 | 114.8 [114.1..115.0] | ĐẠT |
| poly-round-10k-s1 | 10001 | ok | 3508500 | 3508500 | 5 | 2385798 [2379243..2388162] | 0.680 [0.678..0.681] | 0.765 | 238.6 [237.9..238.8] | ĐẠT |
| poly-fill-100k-s1 | 100000 | err | 15607985 | 8752874333 | 5 | 8575880 [8550484..8963448] | 0.549 [0.548..0.574] | 0.798 | 85.8 [85.5..89.6] | ĐẠT |
| poly-miter-100k-s1 | 100000 | err | 10008000 | 20008000 | 5 | 2341679 [2337344..2391862] | 0.234 [0.234..0.239] | 0.256 | 23.4 [23.4..23.9] | ĐẠT |
| poly-round-100k-s1 | 100000 | err | 10008000 | - | 5 | 2336262 [2334186..2380312] | 0.233 [0.233..0.238] | 0.249 | 23.4 [23.3..23.8] | ĐẠT |
| poly-fill-1k-s2 | 1004 | ok | 1405957 | 1405957 | 5 | 1031736 [1030687..1032942] | 0.734 [0.733..0.735] | 1.012 | 1027.6 [1026.6..1028.8] | ĐẠT |
| poly-miter-1k-s2 | 1001 | ok | 208200 | 208200 | 5 | 126244 [125504..126419] | 0.606 [0.603..0.607] | 0.835 | 126.1 [125.4..126.3] | ĐẠT |
| poly-round-1k-s2 | 1001 | ok | 418620 | 418620 | 5 | 313241 [312282..388337] | 0.748 [0.746..0.928] | 1.022 | 312.9 [312.0..387.9] | ĐẠT |
| poly-fill-10k-s2 | 10004 | err | 3269119 | 92679328 | 5 | 1675609 [1670899..1931218] | 0.513 [0.511..0.591] | 0.709 | 167.5 [167.0..193.0] | ĐẠT |
| poly-miter-10k-s2 | 10001 | ok | 2008200 | 2008200 | 5 | 1145716 [1142526..1289032] | 0.571 [0.569..0.642] | 0.768 | 114.6 [114.2..128.9] | ĐẠT |
| poly-round-10k-s2 | 10001 | ok | 4108620 | 4108620 | 5 | 3087076 [3079686..3484649] | 0.751 [0.750..0.848] | 1.015 | 308.7 [307.9..348.4] | ĐẠT |
| poly-fill-100k-s2 | 100000 | err | 15607985 | 8752874333 | 5 | 8530216 [8516197..8741418] | 0.547 [0.546..0.560] | 0.606 | 85.3 [85.2..87.4] | ĐẠT |
| poly-miter-100k-s2 | 100000 | err | 10008000 | 20008000 | 5 | 2306628 [2305971..2340490] | 0.230 [0.230..0.234] | 0.255 | 23.1 [23.1..23.4] | ĐẠT |
| poly-round-100k-s2 | 100000 | err | 10008000 | - | 5 | 2302648 [2301906..2334662] | 0.230 [0.230..0.233] | 0.258 | 23.0 [23.0..23.3] | ĐẠT |
| bez-fill-1k-s1 | 1004 | err | 8843619 | 68770982 | 5 | 4345971 [4341448..4358807] | 0.491 [0.491..0.493] | 0.529 | 4328.7 [4324.2..4341.4] | ĐẠT |
| bez-miter-1k-s1 | 1001 | ok | 5213200 | 5213200 | 5 | 3679536 [3678601..3681182] | 0.706 [0.706..0.706] | 0.746 | 3675.9 [3674.9..3677.5] | ĐẠT |
| bez-round-1k-s1 | 1001 | ok | 5813500 | 5813500 | 5 | 3910149 [3908582..3912424] | 0.673 [0.672..0.673] | 0.734 | 3906.2 [3904.7..3908.5] | ĐẠT |
| bez-fill-10k-s1 | 10004 | err | 1508600 | - | 5 | 719184 [718473..720007] | 0.477 [0.476..0.477] | 0.568 | 71.9 [71.8..72.0] | ĐẠT |
| bez-miter-10k-s1 | 10001 | err | 1008100 | - | 5 | 719017 [718154..719720] | 0.713 [0.712..0.714] | 0.763 | 71.9 [71.8..72.0] | ĐẠT |
| bez-round-10k-s1 | 10001 | err | 1008100 | - | 5 | 719005 [718470..719681] | 0.713 [0.713..0.714] | 0.807 | 71.9 [71.8..72.0] | ĐẠT |
| bez-fill-1k-s2 | 1004 | err | 12401549 | 96872918 | 5 | 6136186 [6123700..6207510] | 0.495 [0.494..0.501] | 0.630 | 6111.7 [6099.3..6182.8] | ĐẠT |
| bez-miter-1k-s2 | 1001 | ok | 7306100 | 7306100 | 5 | 5031140 [5025446..5032184] | 0.689 [0.688..0.689] | 0.747 | 5026.1 [5020.4..5027.2] | ĐẠT |
| bez-round-1k-s2 | 1001 | ok | 8146520 | 8146520 | 5 | 5357919 [5352752..5358124] | 0.658 [0.657..0.658] | 0.712 | 5352.6 [5347.4..5352.8] | ĐẠT |
| bez-fill-10k-s2 | 10004 | err | 1508600 | - | 5 | 767575 [767431..871511] | 0.509 [0.509..0.578] | 0.721 | 76.7 [76.7..87.1] | ĐẠT |
| bez-miter-10k-s2 | 10001 | err | 1008100 | - | 5 | 767908 [767627..873085] | 0.762 [0.761..0.866] | 1.077 | 76.8 [76.8..87.3] | ĐẠT |
| bez-round-10k-s2 | 10001 | err | 1008100 | - | 5 | 767771 [767435..842710] | 0.762 [0.761..0.836] | 1.040 | 76.8 [76.7..84.3] | ĐẠT |

### Chi phí đếm `A` (`Prepared::sweep_activity`) mỗi bước, so với `ACTIVITY_COUNT` = 170

| ca | kết quả | bước | A | mẫu | ns/bước | trạng thái |
|---|---|---:|---:|---:|---:|---|
| poly-fill-1k-s1 | ok | 1003 | 121454 | 5 | 57.9 [57.8..57.9] | ĐẠT |
| poly-fill-10k-s1 | ok | 10003 | 12458507 | 5 | 91.4 [91.4..100.8] | ĐẠT |
| poly-fill-100k-s1 | ok | 99999 | 1242609534 | 5 | 118.7 [118.1..125.3] | ĐẠT |
| poly-fill-1k-s2 | ok | 1003 | 121454 | 5 | 57.8 [57.7..57.9] | ĐẠT |
| poly-fill-10k-s2 | ok | 10003 | 12458507 | 5 | 91.3 [91.2..91.4] | ĐẠT |
| poly-fill-100k-s2 | ok | 99999 | 1242609534 | 5 | 119.0 [118.8..123.0] | ĐẠT |
| bez-fill-1k-s1 | ok | 51053 | 6956529 | 5 | 82.6 [82.4..84.9] | ĐẠT |
| bez-fill-10k-s1 | ok | 296116 | 267146087 | 5 | 113.3 [113.1..114.1] | ĐẠT |
| bez-fill-1k-s2 | ok | 71982 | 9805047 | 5 | 83.5 [83.4..84.9] | ĐẠT |
| bez-fill-10k-s2 | ok | 416751 | 375618326 | 5 | 125.3 [124.4..126.2] | ĐẠT |
| ring-1000-s1 | ok | 1000 | 552 | 5 | 58.5 [58.4..66.6] | ĐẠT |
| ring-10000-s1 | ok | 10000 | 5016 | 5 | 87.3 [87.2..87.6] | ĐẠT |
| ring-99999-s1 | ok | 99999 | 99704 | 5 | 110.4 [109.8..117.9] | ĐẠT |

### Nhiều path trượt cache cùng khung (`burst`, đợt đo; B1..B3 headless, ngân sách cửa sổ; B4 offscreen)

| kịch bản | path | khung tới hết hàng | app tự xin | Σ hoãn | Σ bỏ | `frame_ns` lớn nhất ms | `encode_ns` lớn nhất ms | `upload_ns` lớn nhất ms | probe: khung | công lớn nhất | cận I-P9 | vượt |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| B1 | 100 | 50 | 0 | 2450 | 0 | 74.37 [71.80..81.84] | 8.85 [7.93..9.01] | 0.69 [0.67..0.73] | 50 | 3997826 | 6996980 | 0 |
| B2 | 100 | 6 | 0 | 215 | 0 | 190.46 [183.71..209.74] | 11.24 [8.63..14.86] | 1.71 [1.68..1.87] | 6 | 3955800 | 4416400 | 0 |
| B3 | 100 | 100 | 0 | 4950 | 0 | 906.08 [892.35..940.37] | 83.19 [82.99..112.13] | 47.50 [39.32..51.15] | 100 | 3989400 | 8947700 | 0 |
| B4 | 10 | — (phần `reject`) | — | — | — | — | — | — | 1 | 749300 | 36000000 | 0 |

`reject` (B4, offscreen, mỗi khung 10 path mới): 60 khung, khung lỗi 60 (lỗi Budget 60), path bị bỏ 600, mọi path bị bỏ ở mọi khung, chỉ lỗi Budget: có; p50 `encode_ns` ms 0.549 [0.534..0.641]; p50 `render` ms 0.590 [0.570..0.684].

### Trạng thái từng khoá (bảng đầy đủ của parser, b9 fix1)

```text
PATH_KEY hit_cpu_per_vertex H1=ĐẠT mẫu=5
PATH_KEY create_buffer_init H1=BÁO SỐ mẫu=5
PATH_KEY hit_cpu_per_vertex H2=ĐẠT mẫu=5
PATH_KEY create_buffer_init H2=BÁO SỐ mẫu=5
PATH_KEY hit_cpu_per_vertex H3=ĐẠT mẫu=5
PATH_KEY create_buffer_init H3=BÁO SỐ mẫu=5
PATH_KEY miss_stroke_per_segment stroke1k=ĐẠT mẫu=5
PATH_KEY miss_stroke_per_segment stroke1k:probe=ĐẠT mẫu=5
PATH_KEY miss_stroke_per_segment stroke10k=ĐẠT mẫu=5
PATH_KEY miss_stroke_per_segment stroke10k:probe=ĐẠT mẫu=5
PATH_KEY miss_stroke_per_segment stroke100k=không áp dụng mẫu=0 (bị từ chối như dự kiến)
PATH_KEY ns_le_u poly-fill-1k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-miter-1k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-round-1k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-fill-10k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-miter-10k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-round-10k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-fill-100k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-miter-100k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-round-100k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-fill-1k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-miter-1k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-round-1k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-fill-10k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-miter-10k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-round-10k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-fill-100k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-miter-100k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-round-100k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-fill-1k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-miter-1k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-round-1k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-fill-10k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-miter-10k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-round-10k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-fill-1k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-miter-1k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-round-1k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-fill-10k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-miter-10k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-round-10k-s2=ĐẠT mẫu=5
PATH_KEY acount poly-fill-1k-s1=ĐẠT mẫu=5
PATH_KEY acount poly-fill-10k-s1=ĐẠT mẫu=5
PATH_KEY acount poly-fill-100k-s1=ĐẠT mẫu=5
PATH_KEY acount poly-fill-1k-s2=ĐẠT mẫu=5
PATH_KEY acount poly-fill-10k-s2=ĐẠT mẫu=5
PATH_KEY acount poly-fill-100k-s2=ĐẠT mẫu=5
PATH_KEY acount bez-fill-1k-s1=ĐẠT mẫu=5
PATH_KEY acount bez-fill-10k-s1=ĐẠT mẫu=5
PATH_KEY acount bez-fill-1k-s2=ĐẠT mẫu=5
PATH_KEY acount bez-fill-10k-s2=ĐẠT mẫu=5
PATH_KEY acount ring-1000-s1=ĐẠT mẫu=5
PATH_KEY acount ring-10000-s1=ĐẠT mẫu=5
PATH_KEY acount ring-99999-s1=ĐẠT mẫu=5
PATH_KEY ip9 B1=ĐẠT mẫu=5
PATH_KEY ip11_frames B1=ĐẠT mẫu=5
PATH_KEY create_buffer_init B1=BÁO SỐ mẫu=5
PATH_KEY ip9 B2=ĐẠT mẫu=5
PATH_KEY ip11_frames B2=ĐẠT mẫu=5
PATH_KEY create_buffer_init B2=BÁO SỐ mẫu=5
PATH_KEY ip9 B3=ĐẠT mẫu=5
PATH_KEY ip11_frames B3=ĐẠT mẫu=5
PATH_KEY create_buffer_init B3=BÁO SỐ mẫu=5
PATH_KEY ip9 B4=ĐẠT mẫu=5
```

### Kết luận một lượt (quy tắc đăng ký b9)

| hàng | ngưỡng | kết luận |
|---|---|---|
| hit_cpu_per_vertex | ≤ 100 ns/đỉnh (0,1 µs), mọi cảnh H1..H3 | ĐẠT |
| miss_stroke_per_segment | ≤ 2.000 ns/đoạn, mọi ca không bị từ chối như dự kiến | ĐẠT |
| ns_le_u | ns/u ≤ 1, mọi ca | ĐẠT |
| acount | ≤ 170 ns/bước, mọi ca | ĐẠT |
| ip9 | công mỗi khung ≤ ngân sách + hai path (tất định) | ĐẠT |
| ip11_frames | khung tới hết hàng ≤ số path, app tự xin = 0 (tất định) | ĐẠT |
| create_buffer_init | báo số, không ngưỡng (đủ mẫu ⇒ BÁO SỐ) | BÁO SỐ |

```text
PATH_VERDICT_KEY hit_cpu_per_vertex=ĐẠT
PATH_VERDICT_KEY miss_stroke_per_segment=ĐẠT
PATH_VERDICT_KEY ns_le_u=ĐẠT
PATH_VERDICT_KEY acount=ĐẠT
PATH_VERDICT_KEY ip9=ĐẠT
PATH_VERDICT_KEY ip11_frames=ĐẠT
PATH_VERDICT_KEY create_buffer_init=BÁO SỐ
PATH_DETERMINISTIC_SAME=1
```

## Lượt path 2: bench-pfix2.log

| vòng | tải_ngoài (lõi) | loadavg thô | Δt s | CPU bench (lõi) | busy (lõi) | loại vì tải |
|---:|---:|---:|---:|---:|---:|---|
| 0 | 0.046 | 2.74 | 166.6 | 3.085 | 3.131 | không |
| 1 | 0.048 | 2.87 | 167.5 | 3.077 | 3.125 | không |
| 2 | 0.049 | 3.60 | 168.9 | 3.062 | 3.111 | không |
| 3 | 0.043 | 3.60 | 167.0 | 3.077 | 3.120 | không |
| 4 | 0.045 | 3.52 | 166.9 | 3.084 | 3.129 | không |

Vòng sạch (tải_ngoài < 1.0): 5/5

### Khung có path, cache trúng (`hit`): CPU thêm mỗi đỉnh = (p50 `encode_ns` cảnh − p50 nền) / V

| cảnh | path | V (probe) | I (probe) | Δ byte instance | 12V+4I+32P (probe) | V đóng | khớp | mẫu | Δencode ns/đỉnh | Δ(encode+upload) ns/đỉnh | Δrender ns/đỉnh | Δupload µs/khung | Δupload µs/MiB | Δbuffer |
|---|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|
| H1 | 100 | 6400 | 18600 | 154400 | 154400 | 6400 | có | 5 | 17.52 [17.10..18.80] | 22.44 [21.97..23.84] | 1350.60 [1328.84..1508.63] | 31.8 [31.2..32.2] | 215.7 [211.6..218.9] | 3 |
| H2 | 1 | 10000 | 21510 | 206072 | 206072 | 10000 | có | 5 | 6.99 [6.82..7.26] | 10.77 [10.56..11.14] | 723.57 [627.84..767.88] | 37.9 [37.4..38.8] | 192.7 [190.3..197.3] | 3 |
| H3 | 1 | 22754 | 61206 | 517904 | 517904 | - | có | 5 | 7.03 [6.90..7.15] | 10.25 [10.07..10.36] | 988.02 [888.86..1001.61] | 73.0 [72.2..73.9] | 147.9 [146.1..149.7] | 3 |

### Trượt cache một path mỗi khung (`miss`): ns/đoạn = (p50 `encode_ns` miss − p50 hit) / số đoạn vẽ

| ca | đoạn vẽ | từ chối | vòng không hợp lệ | mẫu Δ / probe | Δencode ns/đoạn | Δrender ns/đoạn | probe `tessellate` ns/đoạn | probe units | trạng thái Δ / probe |
|---|---:|---|---|---:|---:|---:|---:|---:|---|
| stroke1k | 1000 | không | — | 5 / 5 | 145.9 [142.0..148.4] | 326.1 [81.1..853.6] | 125.7 [125.3..125.9] | 208200 | ĐẠT / ĐẠT |
| stroke10k | 10000 | không | — | 5 / 5 | 126.1 [125.8..127.3] | 217.4 [134.3..337.6] | 114.9 [114.1..114.9] | 2008200 | ĐẠT / ĐẠT |
| stroke100k | 99999 | có (U_PATH, D-2) | — | 0 / 0 | — | — | — | 10008000 | không áp dụng / — |

### `tessellate_ns` so với `tessellate_units` (probe, mọi ca; D-4: ns ≤ u)

| ca | đoạn | kết quả | units | u đầy đủ | mẫu | ns trung vị | ns/u | ns/u lần chậm nhất | ns/đoạn | trạng thái |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---|
| poly-fill-1k-s1 | 1004 | ok | 1405957 | 1405957 | 5 | 1029351 [1025992..1056326] | 0.732 [0.730..0.751] | 0.892 | 1025.2 [1021.9..1052.1] | ĐẠT |
| poly-miter-1k-s1 | 1001 | ok | 208200 | 208200 | 5 | 125678 [125334..125857] | 0.604 [0.602..0.605] | 0.889 | 125.6 [125.2..125.7] | ĐẠT |
| poly-round-1k-s1 | 1001 | ok | 358500 | 358500 | 5 | 240363 [239876..240725] | 0.670 [0.669..0.671] | 0.873 | 240.1 [239.6..240.5] | ĐẠT |
| poly-fill-10k-s1 | 10004 | err | 3269119 | 92679328 | 5 | 1703477 [1669034..1707026] | 0.521 [0.511..0.522] | 0.578 | 170.3 [166.8..170.6] | ĐẠT |
| poly-miter-10k-s1 | 10001 | ok | 2008200 | 2008200 | 5 | 1148622 [1141481..1149072] | 0.572 [0.568..0.572] | 0.650 | 114.9 [114.1..114.9] | ĐẠT |
| poly-round-10k-s1 | 10001 | ok | 3508500 | 3508500 | 5 | 2381091 [2374642..2386714] | 0.679 [0.677..0.680] | 0.779 | 238.1 [237.4..238.6] | ĐẠT |
| poly-fill-100k-s1 | 100000 | err | 15607985 | 8752874333 | 5 | 8573625 [8556324..9003183] | 0.549 [0.548..0.577] | 0.778 | 85.7 [85.6..90.0] | ĐẠT |
| poly-miter-100k-s1 | 100000 | err | 10008000 | 20008000 | 5 | 2341736 [2337179..2389613] | 0.234 [0.234..0.239] | 0.255 | 23.4 [23.4..23.9] | ĐẠT |
| poly-round-100k-s1 | 100000 | err | 10008000 | - | 5 | 2337466 [2332393..2381210] | 0.234 [0.233..0.238] | 0.249 | 23.4 [23.3..23.8] | ĐẠT |
| poly-fill-1k-s2 | 1004 | ok | 1405957 | 1405957 | 5 | 1031241 [1028366..1032803] | 0.733 [0.731..0.735] | 0.853 | 1027.1 [1024.3..1028.7] | ĐẠT |
| poly-miter-1k-s2 | 1001 | ok | 208200 | 208200 | 5 | 125822 [125505..126799] | 0.604 [0.603..0.609] | 0.786 | 125.7 [125.4..126.7] | ĐẠT |
| poly-round-1k-s2 | 1001 | ok | 418620 | 418620 | 5 | 313091 [312987..313648] | 0.748 [0.748..0.749] | 1.014 | 312.8 [312.7..313.3] | ĐẠT |
| poly-fill-10k-s2 | 10004 | err | 3269119 | 92679328 | 5 | 1675584 [1672700..1678188] | 0.513 [0.512..0.513] | 0.586 | 167.5 [167.2..167.8] | ĐẠT |
| poly-miter-10k-s2 | 10001 | ok | 2008200 | 2008200 | 5 | 1145275 [1142481..1152886] | 0.570 [0.569..0.574] | 0.625 | 114.5 [114.2..115.3] | ĐẠT |
| poly-round-10k-s2 | 10001 | ok | 4108620 | 4108620 | 5 | 3084764 [3081562..3146548] | 0.751 [0.750..0.766] | 0.857 | 308.4 [308.1..314.6] | ĐẠT |
| poly-fill-100k-s2 | 100000 | err | 15607985 | 8752874333 | 5 | 8533473 [8524473..8643369] | 0.547 [0.546..0.554] | 0.590 | 85.3 [85.2..86.4] | ĐẠT |
| poly-miter-100k-s2 | 100000 | err | 10008000 | 20008000 | 5 | 2411335 [2304469..2665696] | 0.241 [0.230..0.266] | 0.355 | 24.1 [23.0..26.7] | ĐẠT |
| poly-round-100k-s2 | 100000 | err | 10008000 | - | 5 | 2305270 [2301409..2459901] | 0.230 [0.230..0.246] | 0.309 | 23.1 [23.0..24.6] | ĐẠT |
| bez-fill-1k-s1 | 1004 | err | 8843619 | 68770982 | 5 | 4349738 [4344091..4370722] | 0.492 [0.491..0.494] | 0.530 | 4332.4 [4326.8..4353.3] | ĐẠT |
| bez-miter-1k-s1 | 1001 | ok | 5213200 | 5213200 | 5 | 3679402 [3677817..3855906] | 0.706 [0.705..0.740] | 1.015 | 3675.7 [3674.1..3852.1] | ĐẠT |
| bez-round-1k-s1 | 1001 | ok | 5813500 | 5813500 | 5 | 3911451 [3908140..4075890] | 0.673 [0.672..0.701] | 0.923 | 3907.5 [3904.2..4071.8] | ĐẠT |
| bez-fill-10k-s1 | 10004 | err | 1508600 | - | 5 | 719045 [718527..719347] | 0.477 [0.476..0.477] | 0.627 | 71.9 [71.8..71.9] | ĐẠT |
| bez-miter-10k-s1 | 10001 | err | 1008100 | - | 5 | 719270 [718944..722276] | 0.713 [0.713..0.716] | 0.864 | 71.9 [71.9..72.2] | ĐẠT |
| bez-round-10k-s1 | 10001 | err | 1008100 | - | 5 | 718844 [718489..719239] | 0.713 [0.713..0.713] | 0.906 | 71.9 [71.8..71.9] | ĐẠT |
| bez-fill-1k-s2 | 1004 | err | 12401549 | 96872918 | 5 | 6143409 [6135176..6701736] | 0.495 [0.495..0.540] | 0.665 | 6118.9 [6110.7..6675.0] | ĐẠT |
| bez-miter-1k-s2 | 1001 | ok | 7306100 | 7306100 | 5 | 5030735 [5025523..5036732] | 0.689 [0.688..0.689] | 0.815 | 5025.7 [5020.5..5031.7] | ĐẠT |
| bez-round-1k-s2 | 1001 | ok | 8146520 | 8146520 | 5 | 5363639 [5355233..5935801] | 0.658 [0.657..0.729] | 0.861 | 5358.3 [5349.9..5929.9] | ĐẠT |
| bez-fill-10k-s2 | 10004 | err | 1508600 | - | 5 | 768111 [767141..768649] | 0.509 [0.509..0.510] | 0.584 | 76.8 [76.7..76.8] | ĐẠT |
| bez-miter-10k-s2 | 10001 | err | 1008100 | - | 5 | 768457 [767360..821960] | 0.762 [0.761..0.815] | 1.075 | 76.8 [76.7..82.2] | ĐẠT |
| bez-round-10k-s2 | 10001 | err | 1008100 | - | 5 | 767554 [767274..768778] | 0.761 [0.761..0.763] | 0.911 | 76.7 [76.7..76.9] | ĐẠT |

### Chi phí đếm `A` (`Prepared::sweep_activity`) mỗi bước, so với `ACTIVITY_COUNT` = 170

| ca | kết quả | bước | A | mẫu | ns/bước | trạng thái |
|---|---|---:|---:|---:|---:|---|
| poly-fill-1k-s1 | ok | 1003 | 121454 | 5 | 57.9 [57.7..58.1] | ĐẠT |
| poly-fill-10k-s1 | ok | 10003 | 12458507 | 5 | 91.5 [91.4..91.6] | ĐẠT |
| poly-fill-100k-s1 | ok | 99999 | 1242609534 | 5 | 118.9 [117.9..120.3] | ĐẠT |
| poly-fill-1k-s2 | ok | 1003 | 121454 | 5 | 57.8 [57.7..58.0] | ĐẠT |
| poly-fill-10k-s2 | ok | 10003 | 12458507 | 5 | 91.3 [91.3..91.7] | ĐẠT |
| poly-fill-100k-s2 | ok | 99999 | 1242609534 | 5 | 118.5 [117.9..118.9] | ĐẠT |
| bez-fill-1k-s1 | ok | 51053 | 6956529 | 5 | 82.5 [82.3..85.0] | ĐẠT |
| bez-fill-10k-s1 | ok | 296116 | 267146087 | 5 | 113.4 [112.6..114.2] | ĐẠT |
| bez-fill-1k-s2 | ok | 71982 | 9805047 | 5 | 83.5 [83.2..84.0] | ĐẠT |
| bez-fill-10k-s2 | ok | 416751 | 375618326 | 5 | 124.7 [124.4..125.5] | ĐẠT |
| ring-1000-s1 | ok | 1000 | 552 | 5 | 58.4 [58.4..58.5] | ĐẠT |
| ring-10000-s1 | ok | 10000 | 5016 | 5 | 87.2 [87.2..87.4] | ĐẠT |
| ring-99999-s1 | ok | 99999 | 99704 | 5 | 109.9 [109.8..113.5] | ĐẠT |

### Nhiều path trượt cache cùng khung (`burst`, đợt đo; B1..B3 headless, ngân sách cửa sổ; B4 offscreen)

| kịch bản | path | khung tới hết hàng | app tự xin | Σ hoãn | Σ bỏ | `frame_ns` lớn nhất ms | `encode_ns` lớn nhất ms | `upload_ns` lớn nhất ms | probe: khung | công lớn nhất | cận I-P9 | vượt |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| B1 | 100 | 50 | 0 | 2450 | 0 | 71.38 [66.61..75.85] | 8.89 [8.39..9.09] | 0.68 [0.62..0.74] | 50 | 3997826 | 6996980 | 0 |
| B2 | 100 | 6 | 0 | 215 | 0 | 180.56 [179.97..196.18] | 9.28 [9.12..9.53] | 1.62 [1.54..1.76] | 6 | 3955800 | 4416400 | 0 |
| B3 | 100 | 100 | 0 | 4950 | 0 | 918.04 [904.73..930.22] | 88.45 [84.77..113.93] | 47.96 [46.32..48.67] | 100 | 3989400 | 8947700 | 0 |
| B4 | 10 | — (phần `reject`) | — | — | — | — | — | — | 1 | 749300 | 36000000 | 0 |

`reject` (B4, offscreen, mỗi khung 10 path mới): 60 khung, khung lỗi 60 (lỗi Budget 60), path bị bỏ 600, mọi path bị bỏ ở mọi khung, chỉ lỗi Budget: có; p50 `encode_ns` ms 0.537 [0.533..0.650]; p50 `render` ms 0.590 [0.573..0.735].

### Trạng thái từng khoá (bảng đầy đủ của parser, b9 fix1)

```text
PATH_KEY hit_cpu_per_vertex H1=ĐẠT mẫu=5
PATH_KEY create_buffer_init H1=BÁO SỐ mẫu=5
PATH_KEY hit_cpu_per_vertex H2=ĐẠT mẫu=5
PATH_KEY create_buffer_init H2=BÁO SỐ mẫu=5
PATH_KEY hit_cpu_per_vertex H3=ĐẠT mẫu=5
PATH_KEY create_buffer_init H3=BÁO SỐ mẫu=5
PATH_KEY miss_stroke_per_segment stroke1k=ĐẠT mẫu=5
PATH_KEY miss_stroke_per_segment stroke1k:probe=ĐẠT mẫu=5
PATH_KEY miss_stroke_per_segment stroke10k=ĐẠT mẫu=5
PATH_KEY miss_stroke_per_segment stroke10k:probe=ĐẠT mẫu=5
PATH_KEY miss_stroke_per_segment stroke100k=không áp dụng mẫu=0 (bị từ chối như dự kiến)
PATH_KEY ns_le_u poly-fill-1k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-miter-1k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-round-1k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-fill-10k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-miter-10k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-round-10k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-fill-100k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-miter-100k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-round-100k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-fill-1k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-miter-1k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-round-1k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-fill-10k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-miter-10k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-round-10k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-fill-100k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-miter-100k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u poly-round-100k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-fill-1k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-miter-1k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-round-1k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-fill-10k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-miter-10k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-round-10k-s1=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-fill-1k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-miter-1k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-round-1k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-fill-10k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-miter-10k-s2=ĐẠT mẫu=5
PATH_KEY ns_le_u bez-round-10k-s2=ĐẠT mẫu=5
PATH_KEY acount poly-fill-1k-s1=ĐẠT mẫu=5
PATH_KEY acount poly-fill-10k-s1=ĐẠT mẫu=5
PATH_KEY acount poly-fill-100k-s1=ĐẠT mẫu=5
PATH_KEY acount poly-fill-1k-s2=ĐẠT mẫu=5
PATH_KEY acount poly-fill-10k-s2=ĐẠT mẫu=5
PATH_KEY acount poly-fill-100k-s2=ĐẠT mẫu=5
PATH_KEY acount bez-fill-1k-s1=ĐẠT mẫu=5
PATH_KEY acount bez-fill-10k-s1=ĐẠT mẫu=5
PATH_KEY acount bez-fill-1k-s2=ĐẠT mẫu=5
PATH_KEY acount bez-fill-10k-s2=ĐẠT mẫu=5
PATH_KEY acount ring-1000-s1=ĐẠT mẫu=5
PATH_KEY acount ring-10000-s1=ĐẠT mẫu=5
PATH_KEY acount ring-99999-s1=ĐẠT mẫu=5
PATH_KEY ip9 B1=ĐẠT mẫu=5
PATH_KEY ip11_frames B1=ĐẠT mẫu=5
PATH_KEY create_buffer_init B1=BÁO SỐ mẫu=5
PATH_KEY ip9 B2=ĐẠT mẫu=5
PATH_KEY ip11_frames B2=ĐẠT mẫu=5
PATH_KEY create_buffer_init B2=BÁO SỐ mẫu=5
PATH_KEY ip9 B3=ĐẠT mẫu=5
PATH_KEY ip11_frames B3=ĐẠT mẫu=5
PATH_KEY create_buffer_init B3=BÁO SỐ mẫu=5
PATH_KEY ip9 B4=ĐẠT mẫu=5
```

### Kết luận một lượt (quy tắc đăng ký b9)

| hàng | ngưỡng | kết luận |
|---|---|---|
| hit_cpu_per_vertex | ≤ 100 ns/đỉnh (0,1 µs), mọi cảnh H1..H3 | ĐẠT |
| miss_stroke_per_segment | ≤ 2.000 ns/đoạn, mọi ca không bị từ chối như dự kiến | ĐẠT |
| ns_le_u | ns/u ≤ 1, mọi ca | ĐẠT |
| acount | ≤ 170 ns/bước, mọi ca | ĐẠT |
| ip9 | công mỗi khung ≤ ngân sách + hai path (tất định) | ĐẠT |
| ip11_frames | khung tới hết hàng ≤ số path, app tự xin = 0 (tất định) | ĐẠT |
| create_buffer_init | báo số, không ngưỡng (đủ mẫu ⇒ BÁO SỐ) | BÁO SỐ |

```text
PATH_VERDICT_KEY hit_cpu_per_vertex=ĐẠT
PATH_VERDICT_KEY miss_stroke_per_segment=ĐẠT
PATH_VERDICT_KEY ns_le_u=ĐẠT
PATH_VERDICT_KEY acount=ĐẠT
PATH_VERDICT_KEY ip9=ĐẠT
PATH_VERDICT_KEY ip11_frames=ĐẠT
PATH_VERDICT_KEY create_buffer_init=BÁO SỐ
PATH_DETERMINISTIC_SAME=1
```

## Kết luận hai lượt `path` (đăng ký b9)

| hàng | lượt 1 | lượt 2 | kết luận |
|---|---|---|---|
| hit_cpu_per_vertex | ĐẠT | ĐẠT | ĐẠT |
| miss_stroke_per_segment | ĐẠT | ĐẠT | ĐẠT |
| ns_le_u | ĐẠT | ĐẠT | ĐẠT |
| acount | ĐẠT | ĐẠT | ĐẠT |
| ip9 | ĐẠT | ĐẠT | ĐẠT |
| ip11_frames | ĐẠT | ĐẠT | ĐẠT |
| create_buffer_init | BÁO SỐ | BÁO SỐ | BÁO SỐ |

```text
PATH_VERDICT hit_cpu_per_vertex=ĐẠT
PATH_VERDICT miss_stroke_per_segment=ĐẠT
PATH_VERDICT ns_le_u=ĐẠT
PATH_VERDICT acount=ĐẠT
PATH_VERDICT ip9=ĐẠT
PATH_VERDICT ip11_frames=ĐẠT
PATH_VERDICT create_buffer_init=BÁO SỐ
```

### Đọc lại log cũ P1/P2 bằng parser b9 fix1

- Nghiêm ngặt (`parse.py --path-verdict bench-p1.log bench-p2.log --rounds 5`): `PARSE_ERROR bench-p1.log:10: PATHM miss:
  thiếu trường budget_errors`, mã 2: log cũ thiếu ba trường mới (`budget_errors` của `miss`/`reject`, `culled`/`dropped`
  của `hitv`, `result` của `ip9`).
- Thêm ba trường theo giả định, KHÔNG đổi số nào khác (script ngoài repo, chỉ để đọc lại): A1 `budget_errors = errors`
  (bằng chứng trên log cũ: 20/20 dòng "render trả lỗi" đầu khối là `resource budget exceeded`; 30 khối có lỗi đều lỗi ở
  60/60 khung); A2 `culled=0 dropped=0` ở `hitv` (bằng chứng: 30/30 dòng `hitv` có `hits` = số path, `misses` = 0); A3
  `result=ok` ở B1..B3, `result=budget` ở B4 (không kiểm được: probe cũ bỏ qua kết quả của `render`). Đọc với kiểm thứ tự
  bật: `PARSE_ERROR bench-p1-reread.log:562: vòng 1: thứ tự cảnh hit ['base', 'H1', 'H2', 'H3'], cần ['H1', 'H2', 'H3',
  'base'] (xoay theo vòng)` (đúng sai lệch của mục 4). Đọc với kiểm thứ tự tắt (`load_path(..., check_order=False)`): mã 0,
  `PATH_DETERMINISTIC_SAME=1` ở cả hai lượt, mọi khung `ip9`/`bframe` khớp tóm tắt (khung 1..N liền, khung cuối hết hoãn,
  `over` tính lại = 0), mọi `acount` `result=ok`; kết luận hai lượt: 6 hàng ĐẠT, `create_buffer_init` BÁO SỐ; mọi số
  trong bảng giống từng chữ số bảng của parser b9 ở trên. Tức là: dưới giả định A1–A3 và bỏ qua thứ tự, các kiểm mới
  không lật kết luận cũ nào; nhưng hai lượt vẫn bỏ vì sai lệch thứ tự, kết luận lấy theo pfix1/pfix2.

### Phân tích giai đoạn C: bốn khoá không phân giải của `Off` và `Auto` (không đo thêm)

Tính lại bằng `parse.py` (`run_summaries`) trên `bench-off1.log`, `bench-off2b.log`, `bench-auto1.log`. Mỗi hàng là một cặp
(lượt, khoá) không "đủ phân giải"; (i) = < 8 vòng sạch A/B hay A/A' (thêm vòng giúp được), (ii) = IQR A/A' trên vòng sạch
ra ngoài ±2 % (thêm vòng không thu hẹp IQR: IQR là bề rộng của phân bố chênh A/A', số vòng chỉ làm ước lượng của nó ổn
định hơn).

| lượt | khoá | vòng sạch A/B | vòng sạch A/A' | IQR A/A' vòng sạch % | bề rộng IQR (điểm %) | IQR A/A' 24 vòng chưa lọc % | trung vị A/B % | nguyên nhân |
|---|---|---:|---:|---:|---:|---:|---:|---|
| `off1` | `render:Counters` | 17 | 13 | −0,935..+2,021 | 2,96 | −0,99..+1,91 | +0,09 | (ii) |
| `off2b` | `render:Counters` | 17 | 16 | −1,506..+2,298 | 3,80 | −1,22..+2,03 | +0,81 | (ii) |
| `off2b` | `render:Timings` | 12 | 15 | −2,412..+1,028 | 3,44 | −1,97..+0,73 | −0,68 | (ii) |
| `off2b` | `render:GpuTimings` | 9 | 9 | −2,408..+0,519 | 2,93 | −2,43..+1,29 | +1,25 | (ii) |
| `off2b` | `vp:render:M4` | 9 | 7 | −0,771..+2,045 | 2,82 | −0,00..+2,13 | +1,65 | (i) và (ii) |
| `auto1` | `render:Off` | 9 | 12 | −2,004..+1,411 | 3,42 | −1,99..+0,84 | −0,68 | (ii) |
| `auto1` | `render:Timings` | 9 | 9 | −2,702..+0,036 | 2,74 | −1,86..+0,84 | +0,01 | (ii) |
| `auto1` | `render:GpuTimings` | 11 | 9 | −0,951..+2,926 | 3,88 | −1,78..+2,62 | +0,27 | (ii) |
| `auto1` | `vp:render:M4` | 17 | 19 | −2,239..+0,159 | 2,40 | −2,02..+0,82 | −0,44 | (ii) |

8/9 cặp chỉ do (ii); cặp duy nhất có (i) (`vp:render:M4` lượt 2, 7 vòng sạch A/A') cũng có (ii). Bề rộng IQR A/A' 2,40–3,88
điểm %, trong khi "trong ±2 %" chỉ cho tối đa 4 điểm và chỉ khi tâm đúng 0: tâm của IQR lệch ±0,3..1 điểm giữa các lượt,
nên khoá nằm sát biên ±2 % và "đủ phân giải" sẽ phụ thuộc may rủi của mẫu, không phải lượng thông tin. Mỗi lượt, 2–12 trong
24 vòng có hai lần chạy cùng nhị phân chênh > 3 % (`NOISE`) ở một khoá: nhiễu chạy lại của llvmpipe trên home1. Theo quy tắc
của PM cho vòng này ((ii) chiếm ưu thế ⇒ không đo thêm), **không đăng ký và không chạy lượt mới**; hàng giữ CHƯA ĐỦ DỮ
LIỆU. Không nới `NOISE` hay IQR.

## b9 fix2 (2026-12-20): đọc lại mọi lượt bằng parser kiểm ràng buộc chéo (không đo thêm)

Sau Codex `pathb9-r2` (mục 10 của `WP-PATH.md`, b9 fix2). Không lượt đo mới; chỉ kiểm kit trên home1 và cổng cuối.

### Bảng ràng buộc chéo

Bảng đầy đủ ở đầu phần "Chế độ `path`" của `parse.py`: mỗi loại dòng (`OTHERS_*`, ảnh chụp, `PATHM hit|miss|reject|bframe|
bsum`, `PROBE hitv|tess|acount|ip9|ip9sum`) liệt kê từng trường với kiểu, miền, ràng buộc với trường khác cùng dòng, với
dòng khác (cùng vòng; chi tiết với tóm tắt; cùng ca qua các vòng) và với đăng ký 7.1 (scale, kịch bản, cận, số vòng). Mỗi
ô có mã (`CROSS_RULES`, 56 ô) và một trong bốn loại kết quả: E log sai (`PARSE_ERROR`, mã 2; 42 ô), D số tất định lệch giữa
các vòng (`PATH_DETERMINISTIC_DIFF ... [mã]`, mã 1, khoá liên quan CHƯA ĐỦ DỮ LIỆU; 10 ô), I điều kiện dùng số không thoả
(khoá CHƯA ĐỦ DỮ LIỆU, lý do có mã; 3 ô), V kết luận hai lượt chỉ với 5 vòng đăng ký (1 ô). Theo nhóm: lượt 4, ví dụ chung
3, `hit` 4, `hitv` 7, `miss` 5, `reject` 4, `bframe` 5, `bsum` 2, `tess` 7, `acount` 4, `ip9` 5, `ip9sum` 6. Test
`CrossRuleTest` có đúng một đột biến cho mỗi mã (kiểm phủ: tập mã của test = tập mã của parser, cùng loại) và đòi đúng mã
thoát và đúng mã ô trong thông báo.

### Đọc lại `pfix1`, `pfix2` (log kit b9 fix1)

- Đầu vào: đầu ra ĐẦY ĐỦ của `run.sh` mỗi lượt (không phải log bench tách ra), vì hai dòng `OTHERS_START=0`,
  `OTHERS_END=0` của lượt cũ chỉ in ra stdout (dòng 8 và 2.801 ở cả hai tệp), không vào log bench. Parser đọc được đầu ra
  đầy đủ (dòng khác bị bỏ qua; đầu ra parser cũ của chính lượt và `RUN_DONE` nằm sau `OTHERS_END`). Log bench tách cũ
  ⇒ `PARSE_ERROR ...:1: thiếu dòng OTHERS_START=<n> ... [run.others_lines]`, đúng như thiết kế.
- `parse.py --path-verdict pfix1.log pfix2.log --rounds 5 --fix1-log`: mã 0, `PATH_DETERMINISTIC_SAME=1` ở cả hai lượt;
  kết luận: `hit_cpu_per_vertex`, `miss_stroke_per_segment`, `ns_le_u`, `acount`, `ip9`, `ip11_frames` **ĐẠT**,
  `create_buffer_init` **BÁO SỐ**: KHÔNG ĐỔI. So với đầu ra của parser b9 fix1 (`74d539b`, trên log bench tách): mọi
  dòng giống hệt (`diff --strip-trailing-cr`), chỉ khác dòng ghi chú `--fix1-log` ở đầu và tiêu đề "bảng đầy đủ của
  parser, b9 fix2".
- Không `--fix1-log`: `PARSE_ERROR ...:456: PROBE ip9sum: thiếu trường cap1, cap2` (log fix1 không có hai trường mới).
  Với `--fix1-log`, `ip9sum` không có cap nên ô `ip9sum.bound` kiểm theo khoảng suy từ `sum_caps`:
  `4.000.000 + ⌈2·sum_caps/paths⌉ ≤ bound ≤ 4.000.000 + min(sum_caps, 2·U_PATH)` (hai cap lớn nhất ≥ hai lần trung bình,
  mỗi cap ≤ `U_PATH`). Số thật thoả: B1 cận 6.996.980, Σcap 143.268.489; B2 4.416.400 / 20.820.000 (đúng cận dưới: mọi
  path cùng cap); B3 8.947.700 / 242.834.900; B4 36.000.000 / 160.000.000 (10 path cùng ở `U_PATH`).
- Mọi ô E mới khác đều thoả trên log thật, không cần giả định: B3 `bframe` scale 2; `tess` scale khớp hậu tố, số đoạn
  khớp công thức (tô n + 4, nét n + 1, tổng ≤ 100.000) ở 30/30 ca; ca nhận `u_full = units ≤ U_PATH`, ca từ chối
  `verts=- indices=-` và `u_full` `-` hay > `U_PATH`; `hit` V ví dụ = V đóng đăng ký; `ip9` `hits + misses ≤ paths`,
  `deferred ≤ misses`; `miss` `segments = lines + 1`.
- Hai điều log fix1 KHÔNG chứng minh được (ghi chú in ở đầu đầu ra `--fix1-log`): (a) trung vị của probe fix1 là phần tử
  giữa TRÊN khi số lần lặp chẵn (`xs[len/2]`); trung vị mới (trung bình hai phần tử giữa) không lớn hơn, nên một khoá ĐẠT
  theo trung vị cũ vẫn ĐẠT theo trung vị mới (`ns_le_u`, `acount`, khoá `:probe` của trượt cache: ngưỡng là cận trên);
  (b) probe fix1 không kiểm `units`, kết quả, số đỉnh/chỉ số, `A` giống nhau giữa các lần lặp trong một vòng (chỉ có giá
  trị lần cuối); giữa các vòng chúng giống nhau (ô D không báo lệch ở 10 vòng).

### Đọc lại ABBA và kiểm thước đo (loader dùng chung thêm `machine_check`)

Đầu ra đầy đủ của `path-b9-gauge`, `path-b9-off1`, `path-b9-off2b`, `path-b9-auto1` (mỗi tệp đúng một `OTHERS_START=0`
trước vòng đầu và một `OTHERS_END=0` sau vòng cuối): `--gauge ... --rounds 6`, `--verdict off1 off2b --rounds 24`,
`--verdict-one auto1 --rounds 24` cho đầu ra giống hệt parser b9 fix1 (`diff --strip-trailing-cr` rỗng ở cả ba), mã 0:
`GAUGE=PASS`, `VERDICT=CHƯA ĐỦ DỮ LIỆU`, `VERDICT_ONE=CHƯA ĐỦ DỮ LIỆU`, như trước. Log bench tách của các lượt này
cũng bị từ chối `[run.others_lines]`; đọc lại bằng đầu ra đầy đủ.

### Kiểm kit trên home1 (cây `prepare.sh path` của commit kit, không đo)

| Lượt (`remote-check.sh`, tên) | Lệnh | Kết quả |
|---|---|---|
| `pathb9-fix2-kit1` (cây `414bcf7`, commit sau đó sửa lại thành `1fa24bd`) | `cargo fmt --check && cargo clippy -p macon-engine --all-targets --locked -- -D warnings && cargo test -p macon-engine --lib --locked -- perf_probe::kit_ --nocapture` | `REMOTE_EXIT=1`: `cargo fmt --check` báo hai chỗ xuống dòng ở probe (một `panic!`, một `assert!`); sửa đúng như diff của rustfmt |
| `pathb9-fix2-kit2` (cây `1fa24bd`) | như trên | `REMOTE_EXIT=0`: fmt sạch, clippy `-D warnings` sạch, 6 test `kit_` qua (`6 passed; 0 failed`) |
| `pathb9-fix2-kit3` (cây `9eff4ad`) | như trên, thêm `cargo test -p macon-engine --lib --locked -- perf_probe --skip kit_ --list` | `REMOTE_EXIT=0`: 6 `kit_` qua; bộ lọc của lượt đo liệt kê đúng 2 test (`perf_probe_tess`, `perf_probe_frame`) |

Cổng cuối của repo (không đo): `pathb9f2-gate2` ở `19ad597`, `REMOTE_EXIT=0`, `GATE_ALL_OK`, 1.590 test qua, 32 ignored,
unittest kit 182 OK (chi tiết: `WP-PATH.md` mục 10, b9 fix2).

## b9 fix3 (2026-12-20): thiết kế lại phần kiểm chứng của kit (không đo thêm)

Sau Codex `pathb9-r3` (mục 10 của `WP-PATH.md`, b9 fix3). Đây là vòng thứ ba của cùng một lớp lỗi: kit hay parser nhận
dữ liệu không hợp lệ rồi vẫn kết luận. r1 và r2 vá từng chỗ (r2 thêm bảng ràng buộc chéo, mỗi ô một test). Mỗi test chỉ
khoá đúng ca mà người viết nghĩ ra, nên mỗi vòng review lại tìm ra ca mới. Vì vậy fix3 thêm một lớp kiểm không do người
chọn ca: mô hình tham chiếu viết độc lập và đột biến hoá tự động có định luật.

### Phần A: các mục của Codex `pathb9-r3`

Mỗi mục được kiểm trên mã thật trước khi sửa. Cả 10 mục ĐÚNG, không mục nào bác. Với mỗi mục, test mới chạy trên parser
hay script cũ cho kết quả ĐỎ, rồi XANH sau khi sửa.

| Mục | Kiểm trên mã thật | Sửa (commit) | Test đỏ → xanh |
|---|---|---|---|
| 1 (chặn) `prepare.sh` với `out` rỗng, tương đối, trong repo | ĐÚNG: `out=""` qua `[ ! -e ]`, rồi `mkdir -p "/.bench/main"` và `rm -rf "/changes/WP-PATH-perf"` | trước mọi lệnh git: từ chối `out` rỗng, tương đối, là `/`, tên `.`/`..`, thư mục cha chưa có, đã tồn tại, hay nằm trong repo (sau chuẩn hoá `cd -P`); tạo thư mục ra bằng `mkdir` không `-p` trước mọi bước giải nén; mọi `rm -rf` chỉ qua `remove_under`, nhận đúng đường dẫn dưới `$out/` (`b01cd55`) | `RunShTest`: 6 đỏ trên script cũ |
| 2 phép tính float ở ngưỡng | ĐÚNG: `(30,6 / 30 − 1)·100` = 2,0000000000000018 > 2 | đọc mọi số thập phân thành `Fraction`, mọi phép so với ngưỡng là số hữu tỉ chính xác, in số bằng `Decimal` `ROUND_HALF_UP` (`00b9ae5`) | `ExactBoundaryTest` (chênh đúng 2 %, nhiễu đúng 3 %, tải đúng 1 lõi): 3 đỏ |
| 3 cùng một log truyền hai lần | ĐÚNG: `--verdict a a` và `--path-verdict a a` được nhận | `distinct_runs`: khác tệp, khác nội dung, khác ảnh chụp start đầu (bắt cả bản chép và đầu ra đầy đủ của cùng lượt) [run.distinct] (`4f03d92`) | `DistinctRunsTest`: 8 đỏ |
| 4 dòng kết thúc của nhóm probe | ĐÚNG: chỉ xét `ends[-1:]`, dòng `PROBE tess` sau `PROBE end tess` vẫn được nhận | mỗi nhóm (`tess`/`acount`, `hitv`/`ip9`/`ip9sum`) có trạng thái kết thúc riêng; dòng dữ liệu chỉ hợp lệ khi nhóm của nó đang mở; dòng kết thúc đúng loại, đúng thứ tự [probe.order] (`0f13b06`) | `PathMarkerTest` và ô `probe.order`: 6 đỏ |
| 5 probe lệch vẫn xác nhận hàng `miss` | ĐÚNG: probe `[tess.det]` lệch vẫn cho khoá `:probe` KHÔNG ĐẠT | tính tính nhất quán của từng ca `tess` trước mọi hàng dùng nó; probe lệch ⇒ khoá `:probe` CHƯA ĐỦ DỮ LIỆU (`fc99409`) | `PathMissRowTest`: 1 đỏ |
| 6 `run.sh` lọc tiến trình theo chữ | ĐÚNG: `grep -v grep` bỏ `cargo test ... grep_filter`; dòng SSH chứa `cargo clippy` bị đếm nhầm | đọc bảng tiến trình từ `/proc`, phân loại theo tên chương trình (`/proc/<pid>/comm`) và đối số thật, không khớp chuỗi trên cả dòng lệnh; loại đúng PID của `run.sh` và mọi hậu duệ (`42fc9dc`) | `RunShTest`: lọc và đếm, 3 đỏ (chung với mục 7) |
| 7 in command line | ĐÚNG: `ps -eo etime,user,cmd` in nguyên văn | mỗi tiến trình chỉ in `pid`, `comm`, tuổi; không in dòng lệnh (`42fc9dc`) | `test_run_sh_never_prints_command_lines` |
| 8 `reps` lẻ với `ns_median` nửa đơn vị | ĐÚNG: log giả `reps=5`, `ns_median=502000.5` vẫn ĐẠT; probe thật không tạo được | `median_fits_reps`: lẻ ⇒ nguyên, chẵn ⇒ bội 0,5 [tess.median, acount.median]; test nửa đơn vị dùng `reps` chẵn (`3d4c55d`) | 3 đỏ |
| 9 số tải P1/P2 trong danh sách lượt dùng | ĐÚNG | ghi số của pfix1 0,051, pfix2 0,049; P1/P2 ghi là số lịch sử của lượt đã bỏ (`7b9b610`) | — (tài liệu) |
| 10 dòng máy đọc xen giữa bảng | ĐÚNG | in hết bảng trước, các dòng máy đọc vào khối mã riêng sau bảng, ở mọi chế độ; báo cáo này sắp lại bố cục (không đổi số) (`c9fcb0e`, `372250e`) | `LayoutTest`: 1 đỏ; `test_committed_report` khoá tệp này |

### Phần B: mô hình tham chiếu và đột biến hoá (`test_property.py`)

- **Bộ sinh log hợp lệ có đáp án biết trước.** Mỗi log được sinh ở dạng CẤU TRÚC (vòng, ảnh chụp, từng trường của từng
  dòng, viết sẵn thành chữ) rồi mới in ra văn bản. Mỗi dòng mang một vai trò: `ignore` (parser không đọc), `data` hay
  `marker`. Bộ sinh chọn chế độ theo từng hàng (đạt, không đạt, chưa đủ, lệch, nặng tải, sát ngưỡng) để mọi kết luận của
  mọi hàng đều xuất hiện, kể cả mã 1.
- **Mô hình tham chiếu viết lại độc lập** từ quy tắc đăng ký (7.3 cho ABBA, 7.1 và bảng ràng buộc chéo cho `path`). Nó
  đọc cấu trúc, không đọc văn bản, không gọi hàm nào của `parse.py`. Hằng, kiểu trường, phép làm tròn, trung vị, phân vị
  kiểu 7 và luật từ chối là của riêng nó. Parser phải cho đúng các dòng máy đọc, bảng 7.3 từng lượt, cột tải và mã thoát
  của mô hình.
- **Đột biến hoá, mỗi lần đúng MỘT biến đổi:**
  - mức văn bản: xoá, nhân đôi, di chuyển dòng cấu trúc, hoán đổi hai dòng liền nhau, cắt cụt, bỏ dòng cuối, lặp cả tệp,
    chèn `RUN_FAILED`/`RUN_TIMEOUT`, hai đầu vào là cùng một lượt (cùng tệp, bản chép, bản chép có sửa một dòng bỏ qua);
  - mức trường: giá trị biên `0`, `-1`, `nan`, `inf`, `1e30`, `10^30`, chữ, rỗng, `1.5`, `-`; giá trị hợp lệ khác của
    khoá, scale, tên ca, kịch bản, kết quả; đổi tên trường; ảnh chụp, `CLK_TCK`, `OTHERS_*`, lịch ABBA, dòng khung cuối,
    số tiến trình bận của thước đo;
  - quét có hệ thống (`SweepTest`, đường `path`): MỌI lớp trường (loại dòng × kết quả ok/err × trường, và mọi cột ảnh
    chụp) nhận mọi giá trị đúng kiểu gần giá trị cũ (±1 đơn vị, `0`, `-` ↔ số, giá trị khác của enum).
- **Định luật:**
  - (a) TỪ CHỐI (mã 2) khi biến đổi văn bản chạm dòng `data`/`marker`, và khi hai đầu vào là cùng một lượt;
  - (c) ĐÚNG KẾT LUẬN GỐC khi chỉ chạm dòng `ignore`; di chuyển hay hoán đổi chỉ qua dòng `ignore`/`marker` thì (a)
    hoặc (c);
  - mức trường: mô hình làm đáp án (từ chối hay kết luận đầy đủ), parser phải khớp; thêm (b) KHÔNG TỐT HƠN gốc ở mọi
    hàng (không bao giờ nâng CHƯA ĐỦ/KHÔNG ĐẠT lên ĐẠT), trừ `LEGIT_BETTER`; trường trong `MEANINGLESS` chỉ được (a)
    hoặc (c);
  - mọi lần chạy: không lỗi nội bộ (Traceback); có mã 0/1 thì in đủ mọi hàng kết luận.
- **Số đo của lớp kiểm** (seed mặc định `20261220`, in ra stderr; đổi bằng `WP_PATH_PROP_SEED`):

| Test | Số log hay biến đổi | Vi phạm |
|---|---|---|
| `ModelAgreementTest.test_abba` | 350 log hợp lệ (`--verdict`, `--verdict-one`, `--gauge`) | parser = mô hình ở 350 |
| `ModelAgreementTest.test_path` | 350 log hợp lệ (`--path-verdict`, `--path`) | parser = mô hình ở 350 |
| `MutationTest.test_abba` | 1.085 biến đổi (480 văn bản, 600 trường, 5 hai lượt) | 0 |
| `MutationTest.test_path` | 1.220 biến đổi (480 văn bản, 720 trường, 20 hai lượt) | 0 |
| `SweepTest.test_path` | 1.811 biến đổi trên 119 lớp trường | 0 |

  Tổng 4.116 biến đổi. Seed 1, 2, 3 cũng 0 vi phạm (seed 1 và 2 cho lượt quét). Thời gian cục bộ (Windows) khoảng 3
  phút cho cả `test_property.py`.

### Lỗi mới định luật tìm thấy (cả hai đã sửa)

1. **`[abba.sections]`**: nhân đôi dòng `## viewports, mức GpuTimings` (hay `## viewports:`) vẫn cho mã 0. Ba phần của một
   lần chạy ABBA nay phải đúng thứ tự overhead → viewports → viewports GpuTimings, mỗi phần một lần (`3faa18a`,
   `SectionHeaderTest` đỏ 2 trên parser trước đó).
2. **Ảnh chụp hỏng mà đúng dạng làm kết luận TỐT LÊN** (`CLK_TCK=1e30`: `tải_ngoài` ≈ 0 ở mọi vòng nên vòng bị loại vì tải
   thành vòng sạch; cột cây bench của ảnh chụp start đặt về 0; uptime start lùi xa). Bốn ô E mới, chung ABBA, thước đo và
   `path` (`a544e93`; `SnapshotRuleTest` và 4 ô của `CrossRuleTest`, 10 đỏ trên parser trước đó):
   - `[snap.clk]` `CLK_TCK` = 100 (USER_HZ của Linux, x86_64 và aarch64);
   - `[snap.tree]` Δcây bench ≤ Δbusy mỗi vòng;
   - `[snap.order]` uptime và mọi bộ đếm không lùi giữa hai vòng liền nhau;
   - `[snap.cpus]` số CPU suy ra Σ tick / (Δt · CLK_TCK) gần một số nguyên k ≥ 1 (sai số ≤ 2 % k), cùng k ở mọi vòng.
     Log thật: 27,915..27,982 (k = 28) ở mọi lượt b9.

Định luật còn tìm ra một chỗ KHÔNG phải lỗi: giá trị đầu của 4 cột cây bench ở ảnh chụp start vòng đầu không có mốc
trước để đối chiếu. Giá trị nhỏ hơn mà vẫn qua `[snap.tree]` là log hợp lệ, và `tải_ngoài` tính đúng từ nó. Chỗ này vào
`LEGIT_BETTER` (dưới). Bảng ràng buộc chéo nay có 64 ô: 49 E, 10 D, 3 I, 2 V.

### Danh sách trường vô nghĩa (`MEANINGLESS`, 25 mục) và tốt lên hợp lệ (`LEGIT_BETTER`, 8 mục)

Hai danh sách khai tường minh trong `test_property.py`, mỗi mục có lý do; cần PM duyệt.

| Danh sách | Trường | Lý do |
|---|---|---|
| `MEANINGLESS` | ảnh chụp: loadavg 1 phút (`load`), cột thứ hai của `/proc/uptime` (`up2`) | loadavg chỉ in ở bảng tải (7.3 loại vòng theo `tải_ngoài`); `up2` (giây rảnh) không đại lượng nào dùng |
| `MEANINGLESS` | ABBA: p50 `encode` ở `Timings`, `GpuTimings`; viewports p95 `render` và p50 `encode` ở M0, M4, M15 (8 mục) | chỉ báo số, không thuộc bảy số đo bị ràng buộc của 7.3 |
| `MEANINGLESS` | `hit`: `render_p50_ns`, `bytes_uploaded`, `batches`, `passes` | `render` chỉ là cột báo số; ba trường còn lại không dùng |
| `MEANINGLESS` | `miss`: `render_p50_ns`, `instance_bytes`; `reject`: `encode_p50_ns`, `render_p50_ns` | cột báo số hay không dùng (`reject` là B4 ở offscreen, chỉ báo số) |
| `MEANINGLESS` | `bframe`: `frame_ns`, `encode_ns`, `instance_bytes`, `outcome` | chỉ cột "lớn nhất" báo số; `instance_bytes` không dùng; `outcome` là chữ chỉ báo |
| `MEANINGLESS` | `tess`: `ns_max` | lần chậm nhất chỉ báo số (7.1 kết luận theo trung vị); vẫn phải ≥ `ns_median` [tess.ns] |
| `MEANINGLESS` | `acount`: `ns_per_step`, `reason` | `ns_per_step` là bản in sẵn, parser tính lại từ `ns_median`/`steps` và kiểm [acount.ns_per_step]; `reason` chỉ báo |
| `LEGIT_BETTER` | ABBA: `render` ở `Off`, `Counters`, `Timings`, `GpuTimings`; viewports `render` ở M0, M4, M15 (7 mục) | 7.3: hai lần cùng loại chênh > 3 % ⇒ vòng nhiễu, bỏ; bỏ một vòng có thể đổi trung vị và IQR theo chiều tốt hơn, đúng quy tắc |
| `LEGIT_BETTER` | ảnh chụp start vòng đầu: 4 cột cây bench | không có ảnh chụp trước làm mốc (xem trên) |

Ở seed mặc định, không biến đổi nào cần đến `LEGIT_BETTER` (đếm in ra stderr: `{}`). Mô hình vẫn phải khớp đúng ở các
trường này.

### Tái tạo lỗi cũ ⇒ định luật đỏ

Mỗi lỗi của r1, r2, r3 (mục 2, 3, 4, 5, 8) và hai lỗi mới ở trên được dựng lại trong một bản chép `parse.py` NGOÀI repo,
mỗi bản đúng một lỗi. Cả `test_property.py` chạy trên bản chép bằng `WP_PATH_PARSE=<bản chép>`, seed mặc định.

| Lỗi cũ (tái tạo) | Test của `test_property.py` đỏ |
|---|---|
| r1.1 khoá không có kết luận bị bỏ khỏi danh sách bắt buộc của hàng | ModelAgreement path, Mutation path, Sweep path |
| r1.1 ca `acount` `prepare` lỗi bị bỏ qua | ModelAgreement path, Mutation path |
| r1.2 dòng khung `bframe`/`ip9` không đối chiếu với tóm tắt | Mutation path, Sweep path |
| r1.5 `miss` KHÔNG ĐẠT ghép chéo ca | ModelAgreement path, Mutation path |
| r1.6 phân loại từ chối của `miss` chỉ theo errors = frames | ModelAgreement path, Mutation path, Sweep path |
| r1.7 `CLK_TCK` 0 không kiểm, `main` chỉ bắt `DataError` (lỗi gốc) | Mutation ABBA, Mutation path (`ZeroDivisionError` thoát ra) |
| r1.7, chỉ phần `CLK_TCK` không kiểm | Mutation ABBA, Mutation path (lỗi nội bộ) |
| r1.7, chỉ phần `main` không bắt mọi ngoại lệ | **không đỏ**: parser hiện tại không còn đường nào ném lỗi ngoài dự kiến, nên lưới bắt ngoại lệ không quan sát được khi đứng riêng; hai dòng trên cho thấy định luật "không Traceback" đỏ ngay khi có lỗi nội bộ |
| r1.11 không kiểm cache trúng của probe `hitv` | ModelAgreement path, Mutation path |
| r1.12 dải thước đo k = 0 nhận đúng biên 0,25 | ModelAgreement ABBA, Mutation ABBA |
| r2.1 không kiểm cận I-P9 của `ip9sum` | Sweep path |
| r2.2 không kiểm scale của `bframe` | Mutation path, Sweep path |
| r2.3 không kiểm scale của `tess` | Mutation path, Sweep path |
| r2.5 `same()` trả `None` khi lệch | ModelAgreement path, Mutation path, Sweep path |
| r2.6 không kiểm 7.1 Máy (`OTHERS_*`) | Mutation ABBA, Mutation path |
| r2.7 `tess` `result=err` không đòi `verts`/`indices` là `-` | Sweep path |
| r3 mục 2 số học float | ModelAgreement ABBA và path, Mutation ABBA và path, Sweep path |
| r3 mục 3 nhận cùng một lượt hai lần | Mutation ABBA, Mutation path |
| r3 mục 4 dòng kết thúc không theo nhóm | Mutation path |
| r3 mục 5 `miss` dùng probe lệch | Mutation path |
| r3 mục 8 không kiểm `ns_median` theo số lần lặp | Mutation path, Sweep path |
| fix3 mới: dòng đầu phần ABBA lặp lại | Mutation ABBA |
| fix3 mới: không kiểm ảnh chụp như máy thật | Mutation ABBA, Mutation path, Sweep path |

Lượt đầu (chưa có `SweepTest`), r2.1 và r2.7 KHÔNG đỏ. Lý do: đột biến ngẫu nhiên hiếm khi chạm `cap1` của `ip9sum` hay
`verts` của một dòng `tess` `result=err` với một giá trị đúng kiểu. Đó là lỗ hổng của chính lớp kiểm. Đã vá bằng lượt
quét có hệ thống (`4346723`), rồi chạy lại cả bảng.

### Đọc lại log cũ bằng parser cuối

Cùng đầu vào như b9 fix2 (đầu ra đầy đủ của `run.sh`):

- `--path-verdict pfix1 pfix2 --rounds 5 --fix1-log`: mã 0, 6 hàng **ĐẠT**, `create_buffer_init` **BÁO SỐ**;
- `--verdict off1 off2b --rounds 24`: mã 0, CHƯA ĐỦ DỮ LIỆU;
- `--verdict-one auto1 --rounds 24`: mã 0, CHƯA ĐỦ DỮ LIỆU;
- `--gauge gauge --rounds 6`: mã 0, PASS.

Mọi dòng máy đọc giống hệt đầu ra của parser ở đầu fix3 (`c206c01`): 151 dòng `--path-verdict`, 10 `--verdict`, 9
`--verdict-one`, 4 `--gauge`. Toàn bộ đầu ra giống hệt bản sau mục 10. Luật ảnh chụp mới đều thoả trên log thật:
`CLK_TCK` 100, số CPU suy ra 27,915..27,982 (k = 28).

### Cổng cuối (home1, không đo)

`pathb9f3-gate1` ở `4346723` (mọi thay đổi mã và test của fix3; sau đó chỉ commit tài liệu): `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo doc` với `-D warnings`, `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, `check_boundaries.py`, unittest `tools`, unittest kit `WP-PATH-perf` (gồm `test_property.py`), CODEMAP `--check`, `check_user_docs.py`, wasm `cargo check` và `cargo check --tests` với `-D warnings`, nối bằng `&&`, không lọc qua `tail` hay `grep`.
Kết quả `REMOTE_EXIT=0`, in `GATE_ALL_OK`:

- 37 nhóm test: **1.590 qua**, 0 đỏ, **32 ignored** (như b9 fix2);
- unittest `tools` 282 OK; unittest kit 213 OK (0 bỏ qua trên Linux);
- `test_property.py` trên home1 in đúng các số ở trên (350/350 log, 1.085, 1.220, 1.811 biến đổi, 0 vi phạm);
- "Ranh giới kiến trúc: OK", CODEMAP khớp, `check_user_docs: OK`;
- 0 dòng `FAILED`, `Traceback`, `SKIPPED:`, `HANG:`, `UNMEASURED-MODEL-GAP`; 31 `panicked`, 15 `SKIPPED-CAPABILITY` như b9
  fix2. Dòng có chữ `error` là của 17 doctest `compile fail` (cả 17 `ok`), của test stress ngân sách và hai dòng
  `uncaptured GPU error: oom` giữa các test `resource::tests` (các test đó qua; mã sản phẩm không đổi từ `c206c01`).

## b9 fix5 (2026-12-20): định danh lượt và metadata của lượt đo (không đo thêm)

Hai mục chặn của Codex sau fix4. Cả hai được kiểm trên mã thật trước khi sửa, cả hai ĐÚNG.

### Mục 1: định danh lượt lấy từ ảnh chụp đã đọc (`472ca4c`)

Trước sửa, `distinct_runs` so ảnh chụp start đầu theo CHỮ. Hai log cùng số đo mà viết số khác dạng (`0.50` và `0.5`)
được nhận là hai lượt khác nhau. Nay định danh lượt là giá trị đã đọc của ảnh chụp [run.distinct]. `DistinctRunsTest`
(hai chế độ `--verdict`, `--path-verdict`) và `test_identity_uses_parsed_snapshots` chạy trên home1 (Python 3.10.12,
`python3 -I`) với kit của `4a14505` lấy bằng `git archive` vào thư mục mới ngoài repo: ĐỎ (2 FAIL: cả hai chế độ nhận
cùng giá trị số với mã 0; 2 ERROR). Trên kit `472ca4c`: 3 test XANH.

### Mục 2: metadata của lượt đo

Trước sửa, `load_abba` chỉ phân biệt log có dòng `spinners`. Một log `Off` hợp lệ dùng được cho kết luận `Auto`.
`--verdict-one` luôn in tiêu đề `Auto`. Một log `Off` ghép với một log `Auto` (hay hai cặp SHA, hai phiên bản kit) vẫn
thành "hai lượt" của `--verdict`.

Sửa (`1959fd6`):

- `run.sh` ghi dòng ĐẦU TIÊN của log bench (hàm `kit_meta`; lỗi ⇒ `KIT_META_FAILED`, mã 3):
  `KIT_META meta=1 mode=<abba|gauge|path> config=<Off|Auto|path> a=<SHA A> b=<SHA B hay -> tools=<SHA> kit=<băm> rounds=<N>`.
  SHA lấy từ `.bench/commits` của `prepare.sh`. Băm kit là SHA-256 của danh sách "tên tệp, SHA-256 nội dung" của 7 tệp
  trong `KIT_FILES`.
- Mọi chế độ của `parse.py` đòi dòng này và kiểm theo `META_RULES`: `meta.missing`, `meta.lines` (đúng một dòng, trước
  mọi dòng cấu trúc), `meta.fields` (đúng tập trường, đúng miền), `meta.mode`, `meta.config` (`--verdict` `Off`,
  `--verdict-one` `Auto`, `--gauge` `Off`, `path` `path`), `meta.commits` (abba và gauge: a ≠ b; path: b = `-`),
  `meta.rounds` (= `--rounds`), `meta.same` (hai lượt của một kết luận cùng mọi trường), `meta.legacy`. Sai ⇒
  PARSE_ERROR, mã 2, không bao giờ ĐẠT.
- Báo cáo in dòng "Metadata (`KIT_META`)" của từng lượt. Tiêu đề kết luận lấy cấu hình từ metadata, không cố định `Auto`.

Test (`MetadataTest`, 8 test; `RunShTest` thêm 3 test cho `kit_meta`):

- log `Off` bị từ chối ở kết luận `Auto`, log `Auto` bị từ chối ở `--verdict`;
- cặp `Off` + `Auto` bị từ chối; khác `a`, `b`, `tools`, `kit` (cả `path`) bị từ chối;
- thiếu metadata bị từ chối ở cả 7 cách gọi, kể cả khi chỉ thiếu ở lượt 2;
- 64 ca phủ mọi luật của `META_RULES`;
- log tổng hợp hợp lệ qua ở mọi chế độ, đúng tiêu đề;
- `kit_meta` thật của `run.sh`, trên chính các tệp kit, cho dòng mà `check_meta` nhận; băm khớp băm tính bằng Python.

### Đọc log cũ: `--legacy-log NHÃN`

Mọi log của b9 trước fix5 (`off1`, `off2b`, `auto1`, `gauge`, `pfix1`, `pfix2`) không có `KIT_META`. Không có cờ thì
mọi chế độ từ chối chúng [meta.missing]. Với `--legacy-log NHÃN`, parser vẫn đọc và kiểm mọi luật khác, nhưng:

- dòng đầu là `**LỊCH SỬ, KHÔNG CÓ METADATA**`, kèm khối máy đọc `EVIDENCE=legacy label=NHÃN`;
- mọi dòng máy đọc mang tiền tố `LEGACY_` (`LEGACY_VERDICT=…`). Câu "không dòng nào đọc được như kết luận nghiệm thu"
  chỉ đúng với bộ đọc neo đầu dòng: `LEGACY_VERDICT=ĐẠT` vẫn chứa `VERDICT=`, và mã thoát là 0 (mục 4 của QC
  pathb9-fix5). Từ fix6, dòng thành `LEGACY VERDICT: ĐẠT` (không còn `=`) và mã thoát là 3 hay 4, xem mục fix6;
- tiêu đề ghi "cấu hình không rõ (log lịch sử)";
- log CÓ `KIT_META` mà kèm cờ ⇒ từ chối [meta.legacy]; `--fix1-log` chỉ dùng được cùng `--legacy-log`.

Đọc lại 6 log cũ (cục bộ): `off1`+`off2b` `LEGACY_VERDICT=CHƯA ĐỦ DỮ LIỆU`; `auto1` `LEGACY_VERDICT_ONE=CHƯA ĐỦ DỮ LIỆU`;
`gauge` `LEGACY_GAUGE=PASS`; `pfix1`+`pfix2` 6 hàng ĐẠT, `create_buffer_init` BÁO SỐ. Mọi chế độ mã 0, 0 dòng máy đọc
trần. Bỏ tiền tố thì các dòng giống hệt đầu ra của parser `472ca4c`: 10, 9, 4, 151 dòng.

Các mục kết luận ở trên (ABBA `Off`, `Auto`, thước đo, `pfix1`/`pfix2`) là đầu ra của parser trước fix5 trên log không có
metadata. Từ fix5, chúng chỉ là số liệu lịch sử, KHÔNG phải bằng chứng nghiệm thu.

### Lớp kiểm thuộc tính (`b494447`)

Bộ sinh gắn một dòng `KIT_META` hợp lệ cho mỗi kết luận (hai lượt cùng metadata). Mô hình tham chiếu kiểm metadata bằng
mã riêng. Đột biến hoá thêm biến đổi của dòng này: thay giá trị, đổi tên, bỏ, nhân đôi, thêm trường, đảo thứ tự. Mỗi
log hợp lệ thứ tư còn được đọc lại bằng `--legacy-log` (bỏ dòng `KIT_META`): phải ra đúng kết luận của mô hình, chỉ với
dòng `LEGACY_`. Định luật của lớp metadata: TỪ CHỐI, hoặc kết luận GIỐNG gốc; không bao giờ tốt hơn.

Số đo (seed mặc định `20261220`; cục bộ, Windows, 290 giây):

| Test | Số log hay biến đổi | Vi phạm |
|---|---|---|
| `ModelAgreementTest.test_abba` | 350 log hợp lệ, 89 lần đọc lại bằng `--legacy-log` | parser = mô hình ở 350 |
| `ModelAgreementTest.test_path` | 350 log hợp lệ, 38 lần đọc lại bằng `--legacy-log` | parser = mô hình ở 350 |
| `MutationTest.test_abba` | 1.085 biến đổi (480 văn bản, 513 trường, 87 metadata, 5 hai lượt) | 0 |
| `MutationTest.test_path` | 1.219 biến đổi (480 văn bản, 617 trường, 103 metadata, 19 hai lượt) | 0 |
| `SweepTest.test_meta` (mới) | 1.014 biến đổi metadata: mọi khoá, 5 chế độ, từng lượt (951 từ chối, 63 giống gốc) | 0 |
| `SweepTest.test_path` | 1.811 biến đổi trên 119 lớp trường | 0 |

63 ca "giống gốc" là biến đổi để lại metadata vẫn hợp lệ: đảo thứ tự trường, giá trị bằng chính nó, hay SHA hoặc băm kit
khác mà đúng miền ở chế độ một lượt. Metadata không vào số đo, nên kết luận phải giữ nguyên; mô hình và parser cùng giữ.

### Tái tạo lỗi cũ ⇒ test đỏ

Mỗi lỗi cũ được dựng lại trong một bản chép `parse.py` NGOÀI repo (kit `1959fd6`, mỗi bản đúng một chỗ sửa). Chạy trên
home1 (Python 3.10.12, `python3 -I`): `MetadataTest` của `test_parse.py`, rồi `ModelAgreementTest`, `MutationTest`,
`SweepTest.test_meta` của `test_property.py` với `WP_PATH_PARSE=<bản chép>`, seed mặc định. Bản không sửa (đối chứng): mọi
test XANH.

| Lỗi cũ (tái tạo) | `MetadataTest` | `test_property.py` đỏ |
|---|---|---|
| m1: không kiểm cấu hình theo kết luận (log `Off` cho kết luận `Auto`) | 6 FAIL | `SweepTest.test_meta` (6 vi phạm) |
| m2: `--verdict` nhận cả `Off` và `Auto`, không so metadata hai lượt (ghép `Off` + `Auto`, khác SHA, khác kit) | 8 FAIL | `MutationTest` (1), `SweepTest.test_meta` (28) |
| m3: không đòi metadata (như trước fix5) | 89 FAIL | cả ba lớp (mô hình khớp 261/350; 55 và 951 vi phạm) |
| m4: tiêu đề `--verdict-one` cố định `Auto` | 2 FAIL | không (lớp này so dòng máy đọc, không so tiêu đề) |
| m5: log lịch sử in dòng máy đọc trần, không `LEGACY_` | 9 FAIL | `ModelAgreementTest` (khớp 261/350) |

Đột biến ngẫu nhiên của `MutationTest` không bắt m1: 87 biến đổi metadata ABBA không có ca nào đổi `config` sang cấu
hình hợp lệ mà sai kết luận. Lượt quét có hệ thống bắt được, và `MetadataTest` cũng bắt được.

### Đo lại

Không đo lại ở fix5. PM lên kế hoạch đo lại (ABBA `Off`/`Auto` và `path`, chạy một mình trên home1) bằng kit có
`KIT_META`.

Chưa kiểm ở fix5: thân chính của `run.sh` (dựng cây, đo) chưa chạy đầu-cuối với dòng `KIT_META`. Chỉ hàm `kit_meta` và
thứ tự ghi log được test. Lượt đo đầu tiên của PM là lần chạy thật đầu tiên.

### Cổng cuối (home1, không đo)

`pathb9f5c-gate1` ở `e2d4920` (sau đó chỉ commit tài liệu này). Cùng chuỗi lệnh với cổng của fix3, nối bằng `&&`, không
lọc qua `tail` hay `grep`. Kết quả `REMOTE_EXIT=0`, in `GATE_ALL_OK`:

- 37 nhóm test: **1.590 qua**, 0 đỏ, **32 ignored** (như fix3; mã sản phẩm không đổi);
- unittest `tools` 282 OK; unittest kit 232 OK (fix3: 213);
- `test_property.py` trên home1 in đúng các số ở bảng trên, 0 vi phạm;
- "Ranh giới kiến trúc: OK", CODEMAP khớp, `check_user_docs: OK`;
- 0 dòng `FAILED`, `Traceback`, `SKIPPED:`, `HANG:`, `UNMEASURED-MODEL-GAP`; 31 `panicked`, 15 `SKIPPED-CAPABILITY` như
  fix3. Dòng `check_user_docs: 1 vi phạm` giữa unittest `tools` là đầu ra của một test dùng tài liệu mẫu có lỗi.

## b9 fix6 (2026-12-20): sửa theo QC `pathb9-fix5` (không đo thêm)

QC độc lập `qc-pathb9-fix5-r1` kết luận CẦN SỬA, 10 phát hiện. Mỗi phát hiện được kiểm trên mã thật trước khi sửa; cả 10
ĐÚNG. Không đổi tệp `.rs`, Cargo, `deny.toml`, `.github`.

| # | Kiểm trên mã | Sửa | Commit |
|---|---|---|---|
| 1 | Máy dev có `core.autocrlf=true`: `git archive HEAD:changes/WP-PATH-perf run.sh` ra 360 byte CR; thêm `-c core.autocrlf=false` ra 0; archive cả commit ra 0. | `prepare.sh`: mọi `git archive` qua hàm `archive` (`core.autocrlf=false`, `core.eol=lf`); kit có CR ⇒ mã 2. `run.sh`: kiểm CR trước mọi định nghĩa hàm ⇒ `KIT_CRLF`, mã 3. Mỗi dòng lệnh của phép kiểm kết thúc bằng ` #`, nên nó chạy được cả khi chính `run.sh` là CRLF. | `dbb417c` |
| 2 | `run_identity` chỉ lấy ảnh chụp start đầu. | Định danh là MỌI ảnh chụp: khoá uptime và khoá 8 bộ đếm `cpu`, theo giá trị đã đọc. Hai lượt chung bất kỳ khoá nào ⇒ [run.distinct]. `tree` không làm khoá riêng (đầu lượt có thể trùng giữa hai lượt). | `c560a9a` |
| 3 | `check_snapshots` chỉ đòi "không lùi" giữa hai vòng. | Ô mới [snap.gap]: uptime(start vòng r + 1) − uptime(done vòng r) ≤ 10 s (mục dưới). | `c560a9a` |
| 4 | `machine_block` chỉ thêm `LEGACY_`; `main` trả mã gốc (0). | Dòng máy đọc của log lịch sử thành `LEGACY ` + dòng, mọi `=` thành `: `. Mã 3 (mã gốc 0) hay 4 (mã gốc 1); lỗi dữ liệu vẫn 2. | `b2e0a63` |
| 5 | `same_meta` chỉ so `kit` giữa hai lượt; `KIT_FILES` không có `frame_report.rs`. | Parser tính băm kit của chính nó (`own_kit_hash`, cùng đặc tả với `kit_meta`), `kit` khác ⇒ [meta.kit]. `--allow-kit-mismatch` cho qua: cảnh báo ra stderr, tiêu đề ghi "KHÁC kit của parser này", cuối đầu ra có `EVIDENCE=kit-mismatch`. `KIT_META` thêm `fr=` (SHA-256 của `frame_report.rs` ở gốc cây); hai lượt phải cùng `fr`. | `4b5b9ec` |
| 6 | [meta.same] so cả `tools`. | Giữ luật, ghi quy trình (mục dưới). | tài liệu |
| 7 | Lỗi của `sha256sum` trong `$(...)` không lan ra. | `sha_of`: lỗi đọc hay kết quả không phải 64 chữ số hex ⇒ `kit_meta` trả 1 ⇒ `KIT_META_FAILED`, mã 3. | `a6ff9eb` |
| 8 | `run.sh` không kiểm miền trước khi dựng. | `ROUNDS` không viết chuẩn ⇒ mã 2 ngay sau khi đọc `MODE`. SHA của A, B, tools không phải 40 chữ số hex thường (b = `-` khi và chỉ khi path) ⇒ `kit_meta` trả 1, trước khi dựng. | `a6ff9eb` |
| 9 | `\d` khớp chữ số Unicode; `int` của `--rounds` cũng vậy. | `[0-9]` ở mọi biểu thức của parser và của mô hình; `--rounds` phải khớp `[1-9][0-9]*`. | `9cbe296` |
| 10 | Bộ sinh không tạo hai bản của cùng một lượt; một test chép lại biểu thức của mã. | `SameRunTest` (test_property): ba biến đổi hai lượt trên mọi log gốc. Test hành vi thay test chép biểu thức. | `c560a9a` |

Khi viết phép kiểm CR (mục 1), test cục bộ bắt một lỗi riêng của Git Bash: `$'\r'` viết trong `$(...)` bị bỏ khi phân
tích lại, nên bản đầu báo mọi tệp kit có CR. Grep của Git Bash còn đọc tệp ở chế độ văn bản, không thấy CR. Phép kiểm
dùng một biến chứa CR và `grep -U`.

### Trần khoảng giữa hai vòng (mục 3)

Đo trên log bench thật của 9 lượt b9. Các log nằm ở thư mục làm việc của PM, không có trong repo.

| Lượt | Số khoảng | start(r + 1) − done(r), s | Một vòng, s |
|---|---:|---|---|
| `off1`, `off2`, `off2b`, `auto1` (ABBA) | 92 | 0,00..0,01 | 158,95..173,60 |
| `p1`, `p2`, `pfix1`, `pfix2` (path) | 16 | 0,00..0,01 | 166,38..169,77 |
| `gauge` | 5 | 2,00..2,01 | 161,22..166,81 |

`ROUND_GAP_MAX` = 10 s, gấp 5 lần khoảng lớn nhất đã thấy (gauge: dừng và khởi tiến trình bận, `sleep 2`). Xét log ghép
từ lượt X (vòng ≤ r) và lượt Y (vòng > r) trên cùng máy, cùng lần khởi động. Nếu Y chạy sau X, khoảng ở chỗ ghép ít
nhất bằng thời gian dựng của Y cộng r + 1 vòng của Y (> 158 s, thực tế hàng giờ) ⇒ [snap.gap]. Nếu Y chạy trước X,
uptime lùi ⇒ [snap.order]. Đọc lại 6 log lịch sử bằng parser cuối: không log nào bị [snap.gap].

### Quy trình hai lượt (mục 6)

[meta.same] vẫn so `tools`. Đây là phía an toàn. Ở `path`, `tools` quyết định mã đo (`frame_report path` lấy từ HEAD).
Ở `abba` và `gauge`, `tools` chỉ góp kit, và kit đã có `kit=`; nới luật ở đó không làm kết luận đúng hơn mà bỏ một
phép chặn. Quy trình:

1. Dựng cây của CẢ HAI lượt (hai lần `prepare.sh`, hai thư mục ra) từ cùng một HEAD, trước khi commit bất cứ gì, kể cả
   kết quả lượt 1.
2. Nếu phải dựng lại sau khi đã commit: dựng từ đúng commit công cụ của lượt kia (dòng `tools` trong `.bench/commits`
   của cây đó), vd. `git worktree add <thư mục> <SHA tools>` rồi chạy `prepare.sh` từ worktree đó.
3. (b9 fix7, mục 1 của QC `pathb9-fix6` r2) Kết luận NGHIỆM THU chạy bằng `parse.py` của kit ĐÃ ĐO: `parse.py` trong
   cây đo (`changes/WP-PATH-perf` của thư mục `prepare.sh` dựng), hay của worktree ở SHA `tools` của `KIT_META`
   (`git -c core.autocrlf=false worktree add <thư mục> <tools>`; worktree mang `.gitattributes` nên kit giữ LF). Không
   lấy kit bằng `git archive <tools>:changes/WP-PATH-perf` trên máy dev Windows: archive thư mục con không mang
   `.gitattributes`, kit ra CRLF, băm khác ⇒ [meta.kit] oan. Parser HEAD sau một lần sửa kit từ chối log cũ bằng
   [meta.kit]: đúng thiết kế, không phải lỗi. `--allow-kit-mismatch` chỉ đọc để đối chiếu: dòng máy đọc thành
   `KIT-MISMATCH …` không có `=`, mã 5/6, không bao giờ là kết luận.

### Test đỏ-trước

Chạy trên home1 (Python 3.10.12, `python3 -I`) qua `remote-check.sh` (`pathb9f6-rg1`, `pathb9f6-rg2`). Mỗi thư mục là
`git archive` của commit sửa (mọi test) với tệp mã kit của commit cha (`git show`), dựng mới ngoài repo.

| Mục | Test của | Mã của | `test_parse.py` | `test_property.py` (scale 0,3) |
|---|---|---|---|---|
| đối chứng | `258b36f` | `258b36f` | 226 OK | — |
| 1 | `dbb417c` | `258b36f` | 6 FAIL: LF ở cả ba chế độ của prepare.sh, `KIT_CRLF` (2 ca), chuỗi archive | — |
| 7, 8 | `a6ff9eb` | `dbb417c` | 16 FAIL: 10 ca miền của `kit_meta`, sha256sum lỗi, `chmod 000`, 4 ca `ROUNDS` | — |
| 9 | `9cbe296` | `a6ff9eb` | 1 FAIL: chữ số Unicode | — |
| 2, 3, 10 | `c560a9a` | `9cbe296` | 12 FAIL: sửa start vòng 0 (2), chỉ `tree` khác (2), log ghép (4), trần 10 s (4) | `SameRunTest` 2 FAIL (4 + 4 vi phạm) |
| 4 | `b2e0a63` | `c560a9a` | 10 FAIL: mã 3/4, không `VERDICT=` | `ModelAgreementTest` 2 FAIL (khớp 77/105, 93/105) |
| 5 | `4b5b9ec` | `b2e0a63` | 296 FAIL, 8 ERROR (parser cha từ chối trường `fr` mới) | 8 FAIL |
| 5, đột biến `m5k` | `4b5b9ec` | `4b5b9ec`, bỏ đúng phép kiểm [meta.kit] | 12 FAIL: kit của log = kit của parser (7 chế độ), parser khác (2), [meta.kit] (3) | `SweepTest.test_meta` FAIL (3 vi phạm) |
| mọi mục | `4b5b9ec` | `258b36f` | 328 FAIL, 8 ERROR | 8 FAIL |
| cuối | `4b5b9ec` | `4b5b9ec` | 238 OK | 8 OK (scale 0,3); scale 1 ở cổng |

Ở mục 2, parser cha chỉ đỏ với ca sửa start vòng 0. Các ca sửa ảnh chụp sau đó và ca "khác dạng số ở mọi ảnh chụp" vẫn
bị từ chối, vì ảnh chụp start đầu vẫn trùng.

### Còn lại

- `KIT_META` không có chữ ký: chống nhầm, không chống giả. Sửa CẢ uptime và cpu ở MỌI ảnh chụp của một log vẫn tạo
  được "lượt thứ hai" (`test_identity_compares_values_not_text` ghi ranh giới này).
- `fr` chỉ được kiểm miền và so giữa hai lượt. Parser không đối chiếu nó với cây (log có thể đọc ở nơi không có cây).
  Ràng buộc chính của mã đo vẫn là `tools` và `cmp` của `run.sh`.
- `--allow-kit-mismatch` không đổi mã thoát; công cụ đọc kết quả phải đọc dòng `EVIDENCE=`. (Đã sửa ở b9 fix7: mã 5/6,
  dòng `KIT-MISMATCH …` không có `VERDICT=`.)
- [snap.gap] dựa trên lịch hiện tại của `run.sh`. Đổi lịch giữa hai vòng thì phải đo lại phân bố và xét lại trần.
- Thân chính của `run.sh` (dựng, đo) vẫn chưa chạy đầu-cuối; job này không đo.

### Cổng cuối

home1 (`pathb9f6-gate1`, cây `971c42a`, Python 3.10.12), `REMOTE_EXIT=0`, `GATE_ALL_OK`. Lệnh: `cargo fmt --check`,
`clippy --all-targets -D warnings`, `cargo doc -D warnings`, `MACON_REQUIRE_GPU=1 cargo test --workspace` (không
`--skip`), `check_boundaries.py`, unittest `tools`, unittest kit (`python3 -I`), `generate_codemap.py --check`,
`check_user_docs.py`, hai lệnh `cargo check` wasm32.

- `cargo test`: 37 dòng `test result: ok`, 1590 qua, 0 hỏng, 32 bỏ qua theo `#[ignore]` có sẵn. Các dòng `panicked` là
  đầu ra của test chờ panic. Các dòng `SKIPPED-CAPABILITY` là rò scissor 4 mẫu đã biết của llvmpipe, như fix5.
- unittest `tools`: 282 OK. Dòng `check_user_docs: 1 vi phạm` là đầu ra của một test dùng tài liệu mẫu có lỗi.
- unittest kit: 246 OK (238 `test_parse.py`, 8 `test_property.py`), không ca nào bị bỏ qua (trên Windows bỏ qua 8).
  `test_property` scale 1: ABBA và path 350/350 khớp mô hình; biến đổi 1085 (ABBA) và 1219 (path), vi phạm 0; cùng
  lượt 90 + 90 cặp, vi phạm 0; quét metadata 1147 (1081 từ chối), vi phạm 0; quét path 1811, vi phạm 0.

## b9 fix7 (2026-12-20): sửa theo QC `pathb9-fix6` r2 (không đo thêm)

QC `qc-pathb9-fix6-r2`: mười mục của r1 đã sửa đúng, thêm 4 phát hiện mới. Mỗi phát hiện được kiểm trên mã thật trước khi
sửa. Không đổi tệp `.rs`, Cargo, `deny.toml`, `.github`.

| # | Kiểm trên mã | Sửa | Commit |
|---|---|---|---|
| 1 | ĐÚNG. Với `--allow-kit-mismatch`, `check_meta` chỉ ghi log vào danh sách, `machine_block` không đổi dòng nào, `main` giữ mã gốc. Test mới, chạy trên parser cha: hai log hợp lệ `kit=111…1` + cờ ⇒ mã 0, `VERDICT=ĐẠT` neo đầu dòng. Thông báo [meta.kit] còn gợi ý dùng cờ. | Xử lý như `--legacy-log`: mỗi dòng máy đọc thành `KIT-MISMATCH ` + dòng, mọi `=` thành `: ` (vd. `KIT-MISMATCH VERDICT: ĐẠT`). Mã 5 (mã gốc 0) hay 6 (mã gốc 1), không bao giờ 0; lỗi dữ liệu vẫn 2. [meta.kit] chỉ cách đọc bằng parser của kit đã đo, không nhắc cờ. Quy trình: bước 3 của "Quy trình hai lượt" (mục b9 fix6) và `WP-PATH.md` mục 10. | `16a0d82` |
| 2 | ĐÚNG phần cpu. Tự ghép lại `off1` + `off2` ở 23 điểm cắt, phần sau dịch uptime (khoảng 0,01 s) và 4 cột cây một hằng: parser fix6 nhận cả 23 log. Σ tick qua chỗ ghép là 12 888 844..12 945 759, trong khi 28 CPU chỉ cho 28. SAI phần "Δtree qua khoảng ≈ 0": ở lượt `gauge` thật, sau vòng có tiến trình bận, cây tăng 16 713..33 757 tick qua khoảng. Lý do: run.sh `kill` + `wait` các tiến trình đó, nên cutime của shell nhận CPU của chúng. Luật ≈ 0 sẽ từ chối oan lượt gauge thật. | Ô mới [snap.span] (dưới). Cây có trần riêng sau vòng có tiến trình bận. | `29a54df` |
| 3 | ĐÚNG. `snapshot_keys` dùng hai khoá nhưng không test nào ghim từng khoá. Ca ghép của `SameRunTest` bị [run.distinct] chặn trước, nên lớp thuộc tính không phủ riêng [snap.gap]. | `test_identity_compares_values_not_text` thêm hai ca, khác ở mọi ảnh chụp: chỉ uptime, và chỉ cpu (đáp án [run.distinct]). `SameRunTest` thêm log ghép đứng một mình, hai loại, mỗi loại chỉ một ô bắt được: bộ đếm liền mạch với khoảng uptime thật ⇒ [snap.gap]; uptime và cây dịch, cpu như lượt chạy sau ⇒ [snap.span]. | `521cd10`, `29a54df` |
| 4 | ĐÚNG: uptime là khoá riêng, nên hai lượt ở hai lần khởi động máy mà trùng một giá trị uptime thì bị [run.distinct]. Cách hẹp của QC (uptime trùng chỉ tính khi cùng ảnh chụp trùng thêm ít nhất một cột cpu) vẫn chặn ca sửa một ảnh chụp, vì các ảnh chụp khác trùng cả hai trường. Nhưng nó mở một kẽ hở khác: cộng 1 vào cả 8 cột cpu ở mọi ảnh chụp, giữ nguyên uptime, là thành "lượt thứ hai". Nay ca đó bị [run.distinct] vì uptime trùng; ca "chỉ cpu khác ở mọi ảnh chụp" của `test_identity_compares_values_not_text` ghim điều này (đỏ với M2 bên dưới). | Không đổi mã. Ghi giới hạn ở "Còn lại". | tài liệu |

### Ô [snap.span] (mục 2)

Xét khoảng giữa hai vòng, từ ảnh chụp done vòng r − 1 tới ảnh chụp start vòng r. Ô kiểm hai điều, sau khi
[snap.order], [snap.gap], [snap.tree], [snap.cpus] đã qua ở mọi vòng:

- Σ tick tám cột `cpu` tăng k · CLK_TCK · Δuptime, sai số tuyệt đối ≤ k · CLK_TCK · 0,1 s (`SPAN_SLACK`). k là số CPU
  của [snap.cpus]. Lý do: mỗi CPU, bận hay rảnh, cộng đúng CLK_TCK tick mỗi giây.
- Σ 4 cột cây bench tăng ≤ 10 tick (`TREE_GAP_TICKS`), vì giữa hai vòng shell chỉ `touch`. Ngoại lệ: vòng r − 1 có q > 0
  tiến trình bận (dòng `spinners` của gauge). Khi đó trần là q · CLK_TCK · (uptime start r − mốc sinh) + 10. Mốc sinh là
  uptime done vòng r − 2; với vòng 0, chưa có mốc nên lấy start vòng 0 trừ 10 s. Mỗi tiến trình bận là một luồng, nên
  dùng không quá một CPU trong suốt đời nó.

Đo lại trên ảnh chụp của 9 lượt thật. Các dòng ảnh chụp được chép nguyên văn vào `changes/WP-PATH-perf/real_snaps.txt`,
kèm SHA-256 của từng log gốc. Tệp này là dữ liệu của `RealSnapshotTest`, không thuộc `KIT_FILES`.

| Lượt | Khoảng | Σ tick − 28 · 100 · Δuptime, tick | Δcây qua khoảng, tick |
|---|---:|---|---|
| `off1`, `off2`, `off2b`, `auto1` (ABBA) | 92 | −23..+8 | 0..2 |
| `p1`, `p2`, `pfix1`, `pfix2` (path) | 16 | −22..+8 | 0..2 |
| `gauge` | 5 | −27..+12 | 1 sau vòng k = 0; 16 713..33 757 sau vòng k = 1, 2 (dư so với trần, đã cộng 10: 213..415; chưa cộng 10 là 203..405) |
| chỗ ghép `off1` + `off2` (23 điểm cắt) | 23 | 12 888 844..12 945 759 | tuỳ cách sửa |

Trần cpu 280 tick (0,1 s với k = 28) gấp 10 lần độ lệch lớn nhất đã thấy (27 tick, cỡ độ phân giải 0,01 s của uptime),
và nhỏ hơn độ lệch ở chỗ ghép hơn 4 · 10⁴ lần. Khi Y chạy sau X, độ lệch ở chỗ ghép ít nhất bằng k · CLK_TCK · (thời gian
thật giữa hai ảnh chụp), tức ≥ 756 s ở cặp này (cận lỏng), thực tế ≥ một vòng (158 s); QC r3 đo Δuptime thật ở chỗ ghép `off1` + `off2` là 4 611..4 632 s. Trần cây 10 tick gấp 5 lần độ lệch lớn nhất
của ABBA và path.

`RealSnapshotTest` kiểm hai điều. Thứ nhất, cả 9 lượt qua mọi ô ảnh chụp: 113 khoảng, độ lệch lớn nhất 27 tick. Thứ hai,
log ghép `off1` + `off2` bị từ chối ở 23/23 điểm cắt, với cả năm cách sửa phần sau:

| Cách sửa phần sau | Mã từ chối |
|---|---|
| không sửa | [snap.order], [snap.gap] hay [snap.span] |
| dịch uptime (khoảng 0,01 s) | [snap.order] hay [snap.span] |
| dịch uptime và cây (kiểu ghép của QC, lọt fix6 ở 23/23) | [snap.span] |
| dịch uptime và cpu, cây giữ nguyên | [snap.order] hay [snap.span] (cây nhảy ≥ 145 tick) |
| dịch cpu và cây cho liền mạch với khoảng uptime thật | [snap.gap] |

Đọc lại 7 log thật đầy đủ bằng CLI (`--legacy-log`, thêm `OTHERS_*=0` cho log trước fix2): `off1`, `off2`, `off2b`,
`auto1`, `gauge`, `pfix1`, `pfix2` (`--fix1-log`) đều mã 3, không dòng `PARSE_ERROR` nào. `p1`, `p2` có schema trước fix1:
parser fix6 cũng từ chối hai log này ở cùng dòng (`PATHM miss: thiếu trường budget_errors`), không do ảnh chụp. Ảnh chụp
của chúng qua `RealSnapshotTest`.

Bộ sinh log giả của `test_parse.py` (`snap_rounds`) và của `test_property.py` (`gen_snaps`) nay cho bộ đếm liền qua
khoảng giữa hai vòng, như máy thật. `gen_snaps` vẫn lấy đúng các số ngẫu nhiên như trước. Mô hình của `test_property.py`
có luật [snap.span] viết riêng.

### Test đỏ-trước và đột biến

Chạy trên home1 (Python 3.10.12) qua `remote-check.sh` (`pathb9f7-mut1`, `REMOTE_EXIT=0`). Cây là `521cd10`; mỗi
dòng thay `parse.py` tại chỗ (bản của commit cha `0ea3fff`, hay một đột biến của `521cd10`), chạy `test_parse.py` và
`test_property.py` (scale 0,3), rồi trả lại tệp gốc.

| Mã của | `test_parse.py` | `test_property.py` (scale 0,3) |
|---|---|---|
| `521cd10` (đối chứng) | 243 OK | 8 OK |
| `0ea3fff` (parser fix6) | 24 FAIL, 124 ERROR: kit khác mã 0 và có `VERDICT=` (8); bộ đếm không liền qua khoảng được nhận (10); cây gauge (4); lượt thật và log ghép thật (124 ERROR + 2 FAIL, parser cha không nhận đối số `spinners`) | `SameRunTest` 2 FAIL (8 + 8 vi phạm: ghép đứng một mình) |
| M1: bỏ [snap.gap] | 29 FAIL: log ghép thật "liền mạch" (23), trần 10 s (4), log ghép giả (2) | `SameRunTest` 2 FAIL (8 + 8 vi phạm) |
| M2: định danh chỉ khoá uptime | 2 FAIL: "chỉ cpu khác ở mọi ảnh chụp" (ABBA, path) | OK |
| M3: định danh chỉ khoá cpu | 2 FAIL: "chỉ uptime khác ở mọi ảnh chụp" (ABBA, path) | OK |
| M10: bỏ phần cpu của [snap.span] | 31 FAIL: biên cpu và uptime (8), log ghép thật kiểu QC (23) | `SameRunTest` 2 FAIL (8 + 8 vi phạm) |
| M11: bỏ phần cây của [snap.span] | 8 FAIL: biên cây (2), trần gauge (4), log ghép thật dịch uptime và cpu (2) | OK |
| M12: kit khác giữ mã gốc | 8 FAIL | (không chạy) |
| M13: kit khác giữ dòng `KEY=` | 8 FAIL | (không chạy) |
| M14: bỏ ngoại lệ tiến trình bận | 5 FAIL: trần gauge (3), lượt `gauge` thật bị từ chối oan (2) | OK |
| M15: sai số cpu 1 s thay 0,1 s | 8 FAIL: biên cpu và uptime | OK |
| M16: trần cây 100 tick thay 10 | 6 FAIL: biên cây (2), trần gauge (4) | OK |

M2 và M3 không làm lớp thuộc tính đỏ: các biến đổi hai lượt của nó đổi một trường ở một hay mọi ảnh chụp của cả uptime
lẫn cpu, nên một khoá vẫn đủ. `test_parse.py` ghim từng khoá riêng. Các đột biến của phần cây chỉ đỏ ở `test_parse.py`,
vì bộ sinh của lớp thuộc tính không tạo tiến trình bận.

### Còn lại

- Log ghép vẫn lọt nếu phần sau được dịch theo ĐÚNG quan hệ giữa các loại trường: uptime dịch D, tổng hằng dịch của 8 cột cpu
  bằng k·CLK_TCK·D (sai số tới khoảng 280 tick), từng cột cpu vẫn không lùi ở chỗ ghép, và Δcây ở chỗ ghép rơi vào 0..10.
  Cộng CÙNG MỘT hằng cho uptime, cpu và cây thì KHÔNG lọt (`[snap.order]`). Thí nghiệm của QC r3 trên `off1` + `off2`: lọt ở
  23/23 điểm cắt, phải sửa 22..440 trường (fix6: 10..180 trường). Log ghép như vậy qua mọi ô ảnh chụp, và cặp (log ghép,
  lượt gốc của phần sau) cũng qua [run.distinct], nên KẾT LUẬN HAI LƯỢT cũng có thể ra `VERDICT=ĐẠT`. Đây là sửa log có
  chủ đích, cùng loại với giả `KIT_META`: kit chống nhầm, không chống giả. Câu ở "Còn lại" của fix6 ("sửa CẢ uptime và
  cpu ở MỌI ảnh chụp") nói về định danh hai lượt; với log ghép, fix6 lọt khi chỉ dịch uptime và cây, fix7 nâng mức đó lên
  quan hệ uptime–cpu–cây ở trên.
- [run.distinct] từ chối oan khi hai lượt chạy ở hai lần khởi động máy có cửa sổ uptime chồng nhau và tình cờ trùng một
  giá trị uptime. QC ước ≈ 0,6 % ở ABBA và 0,1 % ở path; trong cùng một lần khởi động thì không xảy ra. Thông báo khi đó
  ghi "cùng lượt đo", là sai. Gặp thì chạy lại một lượt. Không áp cách hẹp, lý do ở mục 4 của bảng trên.
- [snap.span] dựa trên lịch hiện tại của run.sh và trên tiến trình bận một luồng. Đổi lịch giữa hai vòng hay đổi tiến
  trình bận thì phải đo lại và xét lại hai trần.
- Máy ngủ (suspend) trong khoảng giữa hai vòng làm uptime tăng mà tick không tăng ⇒ [snap.span] từ chối. Đây là phía an
  toàn: lượt đó vốn không dùng được.
- Thân chính của `run.sh` (dựng, đo) vẫn chưa chạy đầu-cuối; job này không đo.

### Cổng cuối

home1 (`pathb9f7-gate1`, mã như `cc7c87d`, Python 3.10.12), `REMOTE_EXIT=0`, `GATE_ALL_OK`. Lệnh: unittest kit (scale
mặc định), unittest `tools`, `check_boundaries.py`, `generate_codemap.py --check`, `cargo fmt --check`,
`clippy --all-targets -D warnings`, `cargo doc -D warnings`, `MACON_REQUIRE_GPU=1 cargo test --workspace -- --skip
offscreen_`.

- unittest kit: 251 OK (243 `test_parse.py`, 8 `test_property.py`), 347 s. unittest `tools`: 282 OK.
- `cargo test`: 37 dòng `test result: ok`, 1556 qua, 0 hỏng, 30 bỏ qua theo `#[ignore]` có sẵn, 36 lọc bởi
  `--skip offscreen_`; không dòng `FAILED`, `panicked` hay `error`.

## b9 fix8 (2026-12-22): băm và kiểm mọi đầu vào thật của lượt đo (không đo thêm)

Nguồn: bình luận PR #171 (2026-12-21) và việc `b9kit-fix`. Mã: `313febd` và commit test đi sau. Hai lỗ hổng được nêu đều
ĐÚNG, và rà cùng lớp lỗi ra thêm ba chỗ:

| # | Lỗ hổng trên kit fix7 | Nay |
|---|---|---|
| 1 | `KIT_META` chỉ băm `frame_report.rs` và 7 tệp kit; `path_fixtures.rs` (hình đo) không được băm. | Trường `inputs=`: băm của bảng mọi tệp được biên dịch vào đúng nhị phân đo. |
| 2 | `prepare.sh path` không so `rust-toolchain.toml` của HEAD với A. | So thêm `rust-toolchain.toml`, `rust-toolchain`, `.cargo`, `build.rs`; khác ⇒ mã 2, nêu tên tệp. |
| 3 | `abba`, `auto` không so cấu hình trình biên dịch giữa A và B. | `prepare.sh` so (mã 2); `inputs.py collect` kiểm lại sau khi dựng, kể cả `rustc -vV`. |
| 4 | `run.sh` chỉ `cmp` `frame_report.rs` giữa ba cây; `term_grid_bench/workload.rs` và font `include_bytes!` không được so. | A' phải giống A ở mọi đầu vào; B phải giống A ở mọi đầu vào không phải mã sản phẩm. |
| 5 | Cây bị sửa sau `prepare.sh` (hay trong lúc dựng) không bị phát hiện. | `.bench/manifest` (SHA-256 mọi tệp của cây); `verify` trước khi dựng, `collect` so lại sau khi dựng. |

**Danh sách tệp tự sinh.** `inputs.py collect` đọc dep-info (`.d`) mà cargo/rustc ghi cho đúng các nhị phân được đo, nên
thêm một `mod`, `#[path]` hay `include_*!` là tệp đó tự vào bảng. Phần dep-info không ghi được thêm theo quy tắc:
`Cargo.toml` ở các thư mục cha của tệp được biên dịch, `Cargo.lock`, `rust-toolchain[.toml]`, `.cargo/config[.toml]` (trong
cây, ở thư mục cha, ở `CARGO_HOME`) và `rustc -vV` (kênh là `stable`, nên tệp toolchain không cố định trình biên dịch).
`run.sh` in bảng `KIT_INPUT <cây> <sha256> <tên>`; `INPUTS_ONLY=1` dựng, in bảng rồi dừng, không đo.

Bảng thật (home1, `INPUTS_ONLY=1`, cây do `prepare.sh` dựng từ `313febd`, A `9e3c9eb`, B `78b0fb4`), số tệp:

| Đầu vào | path A | auto A | auto B | auto A' | Kit fix7 có băm hay kiểm không |
|---|---:|---:|---:|---:|---|
| `crates/macon-engine/src/**` (path: gồm hai probe) | 137 | 82 | 81 | 82 | path: `git diff` với A lúc dựng cây; abba: chỉ qua SHA commit |
| `examples/frame_report.rs` | 1 | 1 | 1 | 1 | có (`fr=`, `cmp`) |
| `examples/frame_report/path_fixtures.rs` | 1 | – | – | – | **không** (lỗ hổng 1) |
| `examples/term_grid_bench/workload.rs` | 1 | 1 | 1 | 1 | **không** |
| `tests/fonts/**` | 12 | 1 | 1 | 1 | **không** |
| `tests/common/scissor_probe.rs` (bản test của lib) | 1 | – | – | – | **không** |
| `Cargo.toml` ×2, `Cargo.lock` | 3 | 3 | 3 | 3 | path: có; abba: chỉ qua SHA commit |
| `rust-toolchain.toml` | 1 | 1 | 1 | 1 | **không** (lỗ hổng 2) |
| `rustc -vV` | 1 | 1 | 1 | 1 | **không** |
| Cấu hình cargo ngoài cây | 0 | 0 | 0 | 0 | **không** (home1 hiện không có) |

A hiện tại (`9e3c9eb`) chưa có `path_fixtures.rs`, nên tệp này chỉ có ở cây `path`.

**Metadata.** `KIT_META` lên `meta=2`, thêm `inputs=`. Parser đòi trường này, đòi hai lượt cùng `inputs` ([meta.same]) và từ
chối `meta=1`. Log `meta=1` (kit `a02b471`) đọc bằng `parse.py` của chính kit đó.

### Số đo cũ còn hiệu lực không

Không số nào sai vì năm lỗ hổng trên. Căn cứ:

- Mọi cây đều dựng từ commit cố định. `rust-toolchain.toml` (`73cb934`), `Cargo.lock` (`7114b5e`) và `path_fixtures.rs`
  (`d1e03e4`) là cùng blob ở `5542440`, `e4c994d`, `a02b471` và HEAD; toolchain và lock của A, B cũng vậy.
- Dựng lại hôm nay bằng kit mới ra nhị phân `frame_report` **trùng từng byte** với các lượt cũ: `path` `e62d088c…` (= pfix1,
  pfix2), `Auto` A = A' `af85b5ff…`, B `fad9d668…` (= `auto1`; B cũng là B của các lượt `Off`). Vậy trình biên dịch và mọi
  đầu vào của các nhị phân này không đổi. Không dựng lại A cấu hình `Off`.
- Bản test của probe nhúng đường dẫn cây nên không so băm được; hai lượt pfix dùng cùng commit `e4c994d`.

| Hàng của 7.1 | Trạng thái | Phải đo lại? |
|---|---|---|
| CPU `render` p50, `Off` (hai lượt ABBA) | số hợp lệ, kết luận CHƯA ĐỦ DỮ LIỆU | **Có**, hai lượt mới. Lý do là phép đo chưa phân giải, không phải lỗ hổng kit. `off-1` ngày 2026-12-20 bị ngắt ở vòng 19 (`exit 143`), không dùng được. |
| CPU `render` p50, `Auto` | số hợp lệ, kết luận CHƯA ĐỦ DỮ LIỆU | **Có**, cùng lý do. |
| Kiểm thước đo | `GAUGE=PASS` (gồm `gauge-1` ở kit `a02b471`) | **Chạy lại** một lượt trước ABBA: kit đổi, 7.1 đòi thước đo đạt trước. |
| Các hàng `path` (cache trúng, trượt, tessellation, đếm `A`, I-P9, I-P11) | số pfix1, pfix2 còn hiệu lực | Không, xét về các lỗ hổng này. Log của chúng không có `KIT_META` nên vẫn là "lịch sử" theo fix5; có đòi bằng chứng `meta=2` hay không là quyết định của PM. |

Dựng mọi cây của đợt đo từ cùng một HEAD sau khi kit đã chốt: hai lượt của một kết luận phải cùng `tools`, `kit`, `inputs`.

### Test và đột biến

`test_inputs.py`: các test "đổi một byte" lặp trên chính bảng `collect` sinh ra, không trên danh sách viết tay; phần
`prepare.sh`, `run.sh` chạy script thật (cargo và rustc giả). Trên kit cũ: 29 FAIL. Đột biến (home1, `b9kitfix-m`): 34/34 đỏ
(19 ở `inputs.py`, 6 `prepare.sh`, 5 `run.sh`, 4 `parse.py`); lượt đầu có hai đột biến sống (đầu vào ngoài manifest, dòng
manifest sai bị bỏ qua), đã thêm test. Trên cây `path` thật, thêm một byte vào `path_fixtures.rs` ⇒ `INPUTS_FAILED` trước
khi dựng.

### Còn lại

- Không băm: thư viện hệ thống (Mesa/llvmpipe, nhân), biến môi trường (`RUSTFLAGS`, `CARGO_PROFILE_*`), mã crate đăng ký
  (dựa vào checksum của `Cargo.lock` và `--locked`).
- `Cargo.toml`, `Cargo.lock` của B được phép khác A (là phần của sản phẩm), nên khác `[profile]` chỉ thấy trong bảng.
- Manifest chống nhầm, không chống giả, như `KIT_META`.
- PR #203 ghim SHA-256 của `parse.py` này; khi rebase phải đối chiếu lại và cập nhật chỗ ghim.
- Các mục của issue #176: sửa ở b9 fix9, mục dưới.

## b9 fix9 (2026-12-22): năm mục còn lại của review r4, r5 (issue #176, không đo thêm)

Cả năm mục kiểm lại trên kit fix8 đều ĐÚNG, mỗi mục có test đỏ trên kit cũ.

| # | Trên kit fix8 | Nay | Commit |
|---|---|---|---|
| 1 | ABBA: xoá hay cắt cụt cả phần GpuTimings, bỏ hay lặp dòng `## overhead` vẫn mã 0; hai vòng lồng nhau vẫn mã 0. `path`: đảo nguyên khối `probe` lên trước `frame_report` vẫn mã 0. | Mỗi lần chạy phải đủ ba phần, đúng thứ tự, phần cuối đủ ba hàng [abba.sections]; vòng không lồng nhau [snap.order]; `probe` chỉ sau `PATHM done` [part.order]. | `4669e61` |
| 2 | `reps=5`, lần chậm nhất 502.010 ns được nhận, dù probe chỉ dừng khi tổng ≥ 0,2 s hay đủ 30 lần. | [tess.target], [acount.target]: xem dưới. | `49c578e` |
| 3 | `argv` gộp bằng dấu cách: `cargo --color always test` không được đếm, `cargo --color build metadata` bị đếm nhầm. Lõi chọn theo `nproc`: affinity 8–15 thì chọn 4–7. | Đối số giữ ranh giới (byte 0x1f), bỏ qua giá trị của cờ cargo và bash; đếm thêm bí danh `b t r c d` và `cargo bench` (7.1: "không cargo ... hay bench khác"). Lõi lấy từ `Cpus_allowed_list`; tiến trình bận của gauge phải còn sống trước khi đo. | `9da9e87` |
| 4 | Mỗi log bị mở nhiều lần trong một lần gọi parser; docstring còn ghi "đúng hai chỗ khác". | `read_log`: một lần đọc cho mọi bước. Docstring có test đối chiếu với cờ, trường và mã luật. | `c056cb5` |
| 5 | `probe_frame.rs` chép `U_PATH = 16_000_000`. | Dùng `crate::graphics::path::U_PATH`. | `a394f27` |

**Luật số lần lặp.** Log chỉ có trung vị `m`, lần chậm nhất `M`, số lần `n`, nên parser xét cận của tổng:

- `n < 30`: `(⌊n/2⌋ + 1)·m + ⌊(n − 1)/2⌋·M ≥ 0,2 s`. Cận này chặt hơn `n·M ≥ 0,2 s` mà review đề xuất.
- `n > 3`: `⌊(n − 1)/2⌋·m < 0,2 s`, vì `n − 1` lần đầu chưa đạt đích. `acount` không in `M` nên chỉ có chiều này.

Đây là điều kiện cần, không đủ: log giả tinh vi hơn vẫn qua được. Muốn kiểm trọn phải in thêm tổng thời gian; chưa làm vì
đổi dạng dòng `PROBE`. 860 dòng `tess`, `acount` thật (`p1`, `p2`, `pfix1`, `pfix2`) đều thoả, sát nhất 1,03 lần đích.

### Số đo cũ còn hiệu lực không

Còn. Parser fix8 (`1f69efb`) và fix9 cho đầu ra **giống nhau từng byte** trên mọi log thật còn dùng, đọc bằng `--legacy-log`:

| Log | Kết luận (không đổi) | Hiệu lực |
|---|---|---|
| `gauge`, `gauge-1` | `GAUGE: PASS` | Còn. Vẫn phải chạy lại một lượt trước ABBA mới vì kit đổi (7.1). |
| `off1` + `off2b` | CHƯA ĐỦ DỮ LIỆU | Số còn; hàng vẫn phải đo lại vì chưa phân giải, như fix8. |
| `auto1` | CHƯA ĐỦ DỮ LIỆU | Như trên. |
| `pfix1` + `pfix2` | sáu hàng ĐẠT, `create_buffer_init` BÁO SỐ | Còn, ở dạng lịch sử (không có `KIT_META`), như fix8. |
| `p1`, `p2`, `off2`, `off-1` | đã bỏ từ trước | Không dùng, lý do cũ. |

- **Lõi:** home1 có 28 CPU, các lượt cũ ghim 24–27 và spinner ở 0, 1. Với danh sách `0-27`, cách chọn mới ra đúng các lõi đó.
- **`U_PATH`:** cùng giá trị 16.000.000, nên mã đo không đổi hành vi.
- **`OTHERS_*` của lượt cũ:** lọc cũ có thể đã bỏ sót `cargo --color ... test`, bí danh hay `cargo bench` ở hai đầu lượt. Log chỉ
  ghi số đếm nên không kiểm lại được. `rustc` con vẫn được đếm và `tải_ngoài` từng vòng vẫn loại vòng có tải, nên không có
  căn cứ để bỏ số nào.

### Test và đột biến

Đột biến trên bản chép của kit: 43/43 đỏ (20 `parse.py`, 1 docstring, 20 `run.sh`, 2 `probe_frame.rs`). Lượt đầu có hai cái
sống, đã siết test. Mô hình độc lập của `test_property.py` có thêm hai luật này và bộ sinh log theo đúng vòng lặp của probe.

### Tệp mà #203 (kit RTX) ghim

#203 chỉ ghim **một** tệp của nhánh này: `parse.py`, ở `LINUX_PARSE_SHA256` (`changes/WP-PATH-perf-rtx/parse.py`). Chỗ ghim đang
là bản fix7, tức đã lệch từ fix8.

| `changes/WP-PATH-perf/parse.py` | SHA-256 (LF) |
|---|---|
| #203 đang ghim (`29a54df`, fix7) | `f3dc12483000a46154ede4352f2c7189d2877843b05b46d141622ee337a0ead9` |
| fix8 (`313febd`) | `8e258b4a7403a97ca29f873dc83261181f3948cfd0ddb3917b5117ed34b3fe51` |
| **fix9, ghim giá trị này** | `5c2ddb6defb188941c4dd2b6617b2016fbea10f1402cbf78b9f01182c069b24c` |

SHA-256 các tệp kit khác (không bị ghim; băm kit `b03e411396a7c7a6041058fb96ea1adab4f33a7bd37a7f62b80d87c3b25e2142`):

```text
0b6cf7f4eb3977e90e1aad6ab7df1e3f6249b3b02bb7230923a9554092264da6  inputs.py
ed6f2b7842ad7ef6a4756e6e2e79e4481b9ade9f4f7e58fc0135fd3b481efe5e  prepare.sh
7bc21743c8ccca1cff0eeb0d1e1684be43d31b8f051e259a3c06d4b2282247cf  probe_frame.rs
eb55952a144fe4049d9461ec63b14f987a3ceeb87548fab8722b724634247b0b  probe_tess.rs
e3def272bebbf4a0bef2b151d19434a3e9e679df50cad9daba33cd353354660d  run.sh
60f6fb3ffda01365e296d92ec31bf25a3732b0e0f0f57823447ac3f621c241a9  test_inputs.py
593df167334a0620319f33c50388572227941be86e2ce3020510f791650c1366  test_parse.py
445857f94bd4631707bec20fbaa20c081b524bad4269cac05886dba1cc8b689c  test_property.py
5c5f039ce27db0a01a90d8eaf59f3b81a25c269e3a045d20d5957ce0c70a2e22  real_snaps.txt
```

Kiểm với kit #203: chạy trên bản chép của `a24b5f8` (home1; không sửa nhánh #203), `python3 -B -m unittest test_parse test_property`.

| `parse.py` | ghim trong bản chép | kết quả |
|---|---|---|
| bản này | đổi sang SHA-256 mới | 46 test, OK |
| bản fix7 (đối chứng) | giữ nguyên | 46 test, OK |

Vậy #203 chỉ cần đổi `LINUX_PARSE_SHA256` (và SHA commit nguồn đi kèm) để dùng bản này.

Cổng home1 của fix9, mọi lượt `REMOTE_EXIT=0`:

- cổng đủ (`fmt`, `clippy`, `doc`, `test --workspace` bỏ `offscreen_`, ranh giới): 37 nhị phân, 1556 qua, 0 đỏ, 30 bỏ qua (`ignored`);
- cây path có hai probe (dựng bằng `prepare.sh`): `clippy --all-targets` sạch, 6 test `kit_` qua;
- Python: `test_parse` 259, `test_inputs` 22, `tools` 282 và mọi test thuộc tính qua.

### Còn lại

- `== round <i> spinners <k>` với vòng ngoài số vòng đã cấu hình (mục nhỏ của r4) không nằm trong #176 và chưa sửa.
- Bộ lọc tiến trình chỉ chạy ở đầu và cuối lượt; tiến trình ngắn ở giữa chỉ lộ qua `tải_ngoài`.

## b9 đo lại (2026-12-23): hai hàng CPU `Off`, `Auto`

Đăng ký trước khi đo: `WP-PATH.md` mục 10, commit `3c06d7d`. Quy tắc 7.1, ngưỡng, số vòng và kit (bản fix9, băm
`b03e4113…`) không đổi. Mọi số mục này từ log `meta=2`, đọc bằng `parse.py` của cây đo, không dùng cờ `--legacy-log` hay
`--allow-kit-mismatch`. Phần RTX không đo ở đây.

**Kết luận.**

| Hàng | Kết luận | Khoá | Trung vị A/B mọi khoá |
|---|---|---|---|
| CPU `render` p50, `Off`, hai lượt | **CHƯA ĐỦ DỮ LIỆU** | 5/7 ĐẠT; `render:GpuTimings`, `vp:render:M4` chưa đủ; 0 KHÔNG ĐẠT | −1,27..+0,81 % |
| CPU `render` p50, `Auto`, một lượt | **CHƯA ĐỦ DỮ LIỆU** | 6/7 ĐẠT; `render:GpuTimings` chưa đủ; 0 KHÔNG ĐẠT | −0,69..+0,31 % |

Không hàng nào được gọi là đạt. So với lượt cũ (3/7 ở cả hai hàng), nhiều khoá phân giải hơn, nhưng kết luận của hàng
không đổi. Ba cặp (lượt, khoá) chưa đủ phân giải, cả ba đều có từ 10 vòng sạch trở lên ở cả A/B lẫn A/A' và chỉ hỏng ở IQR
A/A' vượt ±2 % (nguyên nhân (ii) của giai đoạn C, fix1):

| Lượt | Khoá | Vòng sạch A/B, A/A' | IQR A/A' % | Trung vị A/B % |
|---|---|---|---|---:|
| `Off` 1 | `vp:render:M4` | 13, 14 | −2,15..−0,46 | +0,01 |
| `Off` 2 | `render:GpuTimings` | 15, 17 | −1,30..+2,30 | +0,81 |
| `Auto` | `render:GpuTimings` | 10, 10 | −0,86..+2,21 | −0,01 |

Khoá hỏng đổi giữa các lượt: `vp:render:M4` hỏng ở `Off` 1 nhưng phân giải ở `Off` 2 và `Auto`; `render:GpuTimings` phân
giải ở `Off` 1. Điều này khớp dự đoán của giai đoạn C là khoá nằm sát biên và phụ thuộc mẫu. Vì vậy không chạy thêm lượt để
chọn cặp đẹp; muốn đóng hàng cần quyết định của PM (đăng ký thiết kế khác, hoặc chấp nhận trạng thái này kèm số).

**Các lượt.** Tên cổng `pathb9-measure-<lượt>`, A `9e3c9eb`, B `78b0fb4`, `tools` `3c06d7d`.

| Lượt | Gửi lúc | loadavg đầu / cuối | OTHERS đầu / cuối | tải_ngoài mỗi vòng (lõi) | Kết quả |
|---|---|---|---|---|---|
| `gauge-1` | 03:33 | 0,27 / 2,69 | 0 / 0 | k = 0: 0,131 và 0,121 | `GAUGE=PASS`, `REMOTE_EXIT=0` |
| `off-1` (**bỏ**) | 04:07 | 0,26 / 2,83 | **17** / 0 | không tính | `RUN_ELIGIBLE=0`, `REMOTE_EXIT=10` |
| `off-1b` (**bỏ**) | 04:17 | 0,24 / – | 0 / – | – | bị PM dừng 05:50 để nhường máy, `REMOTE_EXIT=255`, không có log bench |
| `off-2` (**bỏ**) | 05:40 | – | – | – | bị dừng khi còn chờ khoá, `REMOTE_EXIT=255` |
| `off-1c` (`Off` 1) | 06:00 | 0,22 / 2,23 | 0 / 0 | 0,053..0,081 | `RUN_DONE status=0`, `REMOTE_EXIT=0` |
| `off-2b` (`Off` 2) | 07:32 | 0,25 / 2,55 | 0 / 0 | 0,057..0,103 | `RUN_DONE status=0`, `REMOTE_EXIT=0` |
| `auto-1` | 08:49 | 0,28 / 2,74 | 0 / 0 | 0,078..0,174 | `RUN_DONE status=0`, `REMOTE_EXIT=0` |

- **Lý do bỏ đều có trước khi thấy số.** `off-1`: 17 tiến trình `cargo`/`rustc` của cổng khác lúc bắt đầu, dù cổng ghi "ĐỘC
  QUYỀN". Không tính số A/B nào từ lượt này.
- **Sai lệch so với đăng ký.** Đăng ký ghi bốn lượt; thực tế gửi bảy, theo quy tắc chạy lại. Từ `off-1b`, lệnh trong cổng
  chờ bộ lọc tiến trình của chính `run.sh` rỗng hai lần liền rồi mới gọi `run.sh` (`GUARD`); `run.sh` và cây đo không đổi.
  Bước chờ này cần thật: ở `off-2b` nó chờ 8 lần, tức khoá đã cấp khi còn tiến trình khác.
- **Tải nền cao hơn ngày 2026-12-19** (`off1`, `off2b`, `auto1` cũ tối đa 0,044 lõi). Vẫn dưới `LOAD` = 1,0 nên không vòng nào bị
  loại. Không xác định được tiến trình gây ra; bộ lọc chỉ nhìn đầu và cuối lượt.
- `LOAD_WAIT=ok` ở mọi lượt có đo.
- **Nhị phân** trùng từng byte với các lượt cũ: `Off` A = A' `7aa274bc…`, `Auto` A = A' `af85b5ff…`, B `fad9d668…`.
- **Đầu vào**: `inputs` = `b279722c…` ở `gauge-1`, `off-1c`, `off-2b`; `2aab18dc…` ở `auto-1`.
- **Fixtures** (bình luận PR #171): đã xử lý từ fix8, kiểm lại trên mã, không sửa kit. `path_fixtures.rs` chỉ được biên dịch
  vào cây `path` (A, B chưa có tệp này), và ở đó `inputs=` băm nó qua dep-info. `test_inputs` 22 test, `test_parse` 259,
  `test_property` 8: OK trên home1 trước khi đo.

Đầu ra `parse.py` tính cục bộ trên log bench trùng từng dòng với đầu ra in trên home1 (gauge và ba lượt `--rows`). SHA-256 của
log bench (từ `KIT_META` tới trước `BENCH_RC=`; log ở thư mục làm việc của PM, `results/b9-remeasure`):

```text
fcd15883b337c5eae9caf9530b2c43e6b13ef1861919e39f839b17d615a0a056  bench-gauge-1.log
2695a8e70243f2542ba489f35e1d7523394afdad948598c187ad81131fe55ec7  bench-off-1c.log
3e6c01b1578bd1c5b8fdd3cbc9f8a1cdd60dc127a4906bf7e9a67a6bb2e7cbe6  bench-off-2b.log
faf9410f313125d73a8ca4888e7dd6368da138eb1b0f7c39f5f5bbab558550e3  bench-auto-1.log
```

### Đầu ra thước đo (`parse.py --gauge bench-gauge-1.log --rounds 6`)

Metadata (`KIT_META`): MODE `gauge`, cấu hình `Off`, A `9e3c9eb0fc1b8178fc10ccb88e52196b19bbdb85`, B `78b0fb4185760d11cb6cd01922e3ea1a68d23440`, công cụ `3c06d7d95ac6b9581c0d8e85ca95a9b580252b6f`, kit `b03e411396a7c7a6041058fb96ea1adab4f33a7bd37a7f62b80d87c3b25e2142` (= kit của parser này), frame_report.rs `2b62ed9705923139d1bb598ef0cd26fa3677beff05e2d93889e145ef119368da`, đầu vào `b279722c55cd489c7fdc1a4503112f52753551ca3dc463943ce9517cc648081b`, 6 vòng.

| vòng | tiến trình bận | tải_ngoài (lõi) | loadavg thô | Δt s | CPU bench (lõi) | busy (lõi) | loại vì tải |
|---:|---:|---:|---:|---:|---:|---:|---|
| 0 | 0 | 0.131 | 2.10 | 160.3 | 2.495 | 2.626 | không |
| 1 | 1 | 1.118 | 3.41 | 165.3 | 2.490 | 3.608 | có |
| 2 | 2 | 2.124 | 5.05 | 167.2 | 2.496 | 4.621 | có |
| 3 | 2 | 2.146 | 5.05 | 165.9 | 2.500 | 4.646 | có |
| 4 | 1 | 1.131 | 4.35 | 166.1 | 2.488 | 3.620 | có |
| 5 | 0 | 0.121 | 4.34 | 162.1 | 2.481 | 2.602 | không |

```text
GAUGE_K0 vòng=2 tải_ngoài=0.131, 0.121
GAUGE_K1 vòng=2 tải_ngoài=1.118, 1.131
GAUGE_K2 vòng=2 tải_ngoài=2.124, 2.146
GAUGE=PASS
```

### Đầu ra `Off` (`parse.py --verdict bench-off-1c.log bench-off-2b.log --rounds 24`)

### Lượt 1: bench-off-1c.log

Metadata (`KIT_META`): MODE `abba`, cấu hình `Off`, A `9e3c9eb0fc1b8178fc10ccb88e52196b19bbdb85`, B `78b0fb4185760d11cb6cd01922e3ea1a68d23440`, công cụ `3c06d7d95ac6b9581c0d8e85ca95a9b580252b6f`, kit `b03e411396a7c7a6041058fb96ea1adab4f33a7bd37a7f62b80d87c3b25e2142` (= kit của parser này), frame_report.rs `2b62ed9705923139d1bb598ef0cd26fa3677beff05e2d93889e145ef119368da`, đầu vào `b279722c55cd489c7fdc1a4503112f52753551ca3dc463943ce9517cc648081b`, 24 vòng.

24 vòng đủ 6 lần chạy (2 A, 2 B, 2 A2); vòng nhiễm: hai lần cùng loại chênh > 3 % (theo số đo) hoặc tải_ngoài >= 1.0 lõi (loadavg thô chỉ báo cáo)
Vòng tải_ngoài >= 1.0 (loại mọi số đo): 0/24

| vòng | tải_ngoài (lõi) | loadavg thô | Δt s | CPU bench (lõi) | busy (lõi) | loại vì tải |
|---:|---:|---:|---:|---:|---:|---|
| 0 | 0.064 | 2.42 | 159.4 | 2.494 | 2.558 | không |
| 1 | 0.070 | 2.72 | 160.1 | 2.492 | 2.562 | không |
| 2 | 0.072 | 2.72 | 159.7 | 2.493 | 2.564 | không |
| 3 | 0.064 | 2.41 | 161.0 | 2.487 | 2.551 | không |
| 4 | 0.081 | 2.53 | 160.6 | 2.486 | 2.567 | không |
| 5 | 0.067 | 2.64 | 160.1 | 2.497 | 2.564 | không |
| 6 | 0.076 | 2.79 | 160.4 | 2.488 | 2.564 | không |
| 7 | 0.072 | 2.79 | 159.9 | 2.495 | 2.567 | không |
| 8 | 0.073 | 2.45 | 160.4 | 2.492 | 2.566 | không |
| 9 | 0.069 | 3.09 | 161.2 | 2.484 | 2.553 | không |
| 10 | 0.063 | 3.09 | 160.3 | 2.490 | 2.553 | không |
| 11 | 0.069 | 3.05 | 161.0 | 2.490 | 2.559 | không |
| 12 | 0.061 | 3.05 | 162.0 | 2.480 | 2.541 | không |
| 13 | 0.059 | 2.64 | 160.1 | 2.491 | 2.550 | không |
| 14 | 0.057 | 2.64 | 161.4 | 2.484 | 2.541 | không |
| 15 | 0.061 | 3.19 | 160.7 | 2.490 | 2.551 | không |
| 16 | 0.055 | 3.38 | 160.8 | 2.488 | 2.543 | không |
| 17 | 0.063 | 3.38 | 159.9 | 2.492 | 2.555 | không |
| 18 | 0.060 | 3.10 | 160.1 | 2.492 | 2.553 | không |
| 19 | 0.065 | 3.29 | 161.0 | 2.482 | 2.547 | không |
| 20 | 0.059 | 3.29 | 160.6 | 2.484 | 2.544 | không |
| 21 | 0.056 | 2.89 | 160.4 | 2.490 | 2.546 | không |
| 22 | 0.059 | 2.51 | 160.8 | 2.491 | 2.550 | không |
| 23 | 0.053 | 2.38 | 160.1 | 2.489 | 2.541 | không |

#### A (nhánh) / B (main), chưa lọc

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 24 | -0.36 | -1.33..+0.40 | -2.79..+4.74 | 7/24 | 31.101 / 31.245 | 0 |
| render:Counters | 24 | +0.21 | -1.32..+1.17 | -3.47..+5.85 | 14/24 | 31.506 / 31.469 | 0 |
| render:Timings | 24 | +0.15 | -1.47..+0.94 | -3.62..+5.27 | 14/24 | 31.606 / 31.515 | 0 |
| render:GpuTimings | 24 | -0.19 | -1.92..+1.45 | -4.42..+4.24 | 12/24 | 29.198 / 29.142 | 0 |
| encode:Timings | 24 | +1.33 | -0.77..+3.30 | -11.32..+21.89 | 15/24 | 2.957 / 2.896 | 0 |
| encode:GpuTimings | 24 | -1.06 | -3.19..+2.06 | -11.61..+9.14 | 10/24 | 2.593 / 2.650 | 0 |
| vp:render:M0 | 24 | -0.37 | -1.26..+0.58 | -5.26..+3.83 | 9/24 | 5.905 / 5.928 | 0 |
| vp:render:M4 | 24 | -0.07 | -1.83..+0.92 | -3.01..+5.98 | 11/24 | 7.092 / 7.100 | 0 |
| vp:render:M15 | 24 | +0.06 | -0.90..+1.42 | -1.65..+3.31 | 13/24 | 11.062 / 11.017 | 0 |
| vp:render95:M0 | 24 | +0.18 | -1.70..+1.41 | -3.78..+3.33 | 13/24 | 7.267 / 7.244 | 0 |
| vp:render95:M4 | 24 | -0.02 | -0.72..+1.02 | -2.39..+4.15 | 12/24 | 8.987 / 9.012 | 0 |
| vp:render95:M15 | 24 | +0.01 | -0.61..+0.84 | -2.62..+2.58 | 12/24 | 13.710 / 13.686 | 0 |
| vp:encode:M0 | 24 | +0.96 | -0.63..+3.17 | -2.55..+7.84 | 15/24 | 0.079 / 0.078 | 0 |
| vp:encode:M4 | 24 | +0.79 | +0.40..+1.59 | -3.09..+3.20 | 19/24 | 0.127 / 0.126 | 0 |
| vp:encode:M15 | 24 | +0.52 | +0.36..+1.24 | -0.62..+2.30 | 19/24 | 0.244 / 0.242 | 0 |

#### A (nhánh) / B (main), đã loại vòng nhiễm

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 17 | -0.12 | -0.87..+1.23 | -2.39..+4.74 | 6/17 | 31.110 / 31.161 | 7 |
| render:Counters | 11 | +0.10 | -1.21..+1.55 | -3.47..+5.85 | 6/11 | 31.586 / 31.627 | 13 |
| render:Timings | 13 | +0.20 | -0.65..+0.47 | -3.43..+3.04 | 8/13 | 31.775 / 31.665 | 11 |
| render:GpuTimings | 10 | +0.04 | -1.54..+1.57 | -4.42..+4.24 | 5/10 | 29.370 / 29.245 | 14 |
| encode:Timings | 3 | -0.65 | -4.38..+6.40 | -8.11..+13.46 | 1/3 | 2.966 / 2.985 | 21 |
| encode:GpuTimings | 0 | — | — | — | — | — | 24 |
| vp:render:M0 | 14 | -0.34 | -0.99..+0.84 | -5.26..+3.83 | 6/14 | 5.917 / 5.921 | 10 |
| vp:render:M4 | 13 | +0.01 | -1.66..+0.91 | -2.42..+5.98 | 7/13 | 7.098 / 7.097 | 11 |
| vp:render:M15 | 17 | +0.02 | -0.60..+1.35 | -1.65..+2.48 | 9/17 | 11.070 / 11.022 | 7 |
| vp:render95:M0 | 9 | +1.06 | +0.01..+1.50 | -3.78..+3.33 | 7/9 | 7.327 / 7.232 | 15 |
| vp:render95:M4 | 19 | -0.23 | -1.06..+0.58 | -2.39..+2.22 | 8/19 | 8.977 / 9.038 | 5 |
| vp:render95:M15 | 15 | -0.26 | -1.06..+0.96 | -2.62..+2.58 | 7/15 | 13.688 / 13.660 | 9 |
| vp:encode:M0 | 14 | +0.65 | -1.58..+3.16 | -2.55..+4.55 | 8/14 | 0.079 / 0.079 | 10 |
| vp:encode:M4 | 20 | +0.59 | +0.40..+1.59 | -1.58..+2.82 | 16/20 | 0.127 / 0.126 | 4 |
| vp:encode:M15 | 23 | +0.62 | +0.41..+1.24 | -0.62..+2.30 | 19/23 | 0.244 / 0.242 | 1 |

#### A / A' (sàn nhiễu A/A), chưa lọc

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 24 | -0.20 | -0.97..+0.69 | -3.41..+2.94 | 10/24 | 31.101 / 31.133 | 0 |
| render:Counters | 24 | -0.40 | -1.23..+1.00 | -3.21..+3.70 | 10/24 | 31.506 / 31.489 | 0 |
| render:Timings | 24 | +0.01 | -1.65..+1.21 | -4.04..+3.60 | 12/24 | 31.606 / 31.540 | 0 |
| render:GpuTimings | 24 | -0.35 | -1.91..+1.28 | -4.29..+4.22 | 10/24 | 29.198 / 29.367 | 0 |
| encode:Timings | 24 | -2.27 | -4.10..+4.34 | -9.47..+11.09 | 10/24 | 2.957 / 2.986 | 0 |
| encode:GpuTimings | 24 | -0.40 | -4.40..+3.81 | -10.12..+14.08 | 10/24 | 2.593 / 2.619 | 0 |
| vp:render:M0 | 24 | +0.26 | -0.90..+1.54 | -3.56..+3.26 | 13/24 | 5.905 / 5.870 | 0 |
| vp:render:M4 | 24 | -0.93 | -1.87..-0.16 | -3.39..+3.31 | 5/24 | 7.092 / 7.130 | 0 |
| vp:render:M15 | 24 | +0.06 | -0.45..+1.09 | -2.01..+3.06 | 13/24 | 11.062 / 11.020 | 0 |
| vp:render95:M0 | 24 | +0.09 | -1.02..+1.09 | -3.01..+3.39 | 13/24 | 7.267 / 7.257 | 0 |
| vp:render95:M4 | 24 | -0.08 | -0.87..+0.54 | -1.91..+2.95 | 12/24 | 8.987 / 9.001 | 0 |
| vp:render95:M15 | 24 | -0.17 | -1.08..+0.38 | -3.15..+1.43 | 10/24 | 13.710 / 13.736 | 0 |
| vp:encode:M0 | 24 | +0.00 | -1.43..+1.91 | -2.50..+4.55 | 11/24 | 0.079 / 0.079 | 0 |
| vp:encode:M4 | 24 | -0.40 | -1.18..+0.49 | -3.44..+2.38 | 9/24 | 0.127 / 0.127 | 0 |
| vp:encode:M15 | 24 | +0.21 | -0.26..+0.62 | -2.61..+1.04 | 13/24 | 0.244 / 0.243 | 0 |

#### A / A' (sàn nhiễu A/A), đã loại vòng nhiễm

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 14 | -0.02 | -0.51..+0.95 | -1.72..+2.94 | 7/14 | 31.082 / 31.088 | 10 |
| render:Counters | 11 | -0.83 | -1.24..+1.78 | -3.21..+3.70 | 5/11 | 31.610 / 31.634 | 13 |
| render:Timings | 13 | +0.10 | -0.97..+1.08 | -2.50..+3.32 | 8/13 | 31.775 / 31.616 | 11 |
| render:GpuTimings | 10 | +0.62 | -0.42..+1.77 | -3.82..+4.17 | 6/10 | 29.345 / 29.339 | 14 |
| encode:Timings | 3 | -3.42 | -3.96..-2.90 | -4.51..-2.39 | 0/3 | 2.955 / 3.071 | 21 |
| encode:GpuTimings | 2 | -2.10 | -2.32..-1.88 | -2.54..-1.66 | 0/2 | 2.595 / 2.650 | 22 |
| vp:render:M0 | 9 | -0.65 | -1.20..+0.03 | -3.56..+2.17 | 3/9 | 5.874 / 5.926 | 15 |
| vp:render:M4 | 14 | -1.64 | -2.15..-0.46 | -3.39..+3.31 | 2/14 | 7.085 / 7.144 | 10 |
| vp:render:M15 | 17 | +0.01 | -0.31..+0.78 | -2.01..+2.74 | 9/17 | 11.028 / 11.010 | 7 |
| vp:render95:M0 | 7 | +0.27 | -1.16..+0.91 | -3.01..+2.41 | 5/7 | 7.260 / 7.258 | 17 |
| vp:render95:M4 | 17 | -0.30 | -0.86..+0.16 | -1.91..+0.91 | 7/17 | 8.977 / 9.001 | 7 |
| vp:render95:M15 | 18 | -0.37 | -1.29..+0.25 | -3.15..+1.43 | 6/18 | 13.702 / 13.744 | 6 |
| vp:encode:M0 | 9 | +1.88 | +1.29..+2.53 | -2.48..+3.16 | 7/9 | 0.080 / 0.079 | 15 |
| vp:encode:M4 | 17 | -0.40 | -0.78..+0.40 | -2.33..+1.58 | 6/17 | 0.127 / 0.127 | 7 |
| vp:encode:M15 | 23 | +0.21 | -0.21..+0.62 | -1.23..+1.04 | 13/23 | 0.244 / 0.243 | 1 |

#### Quy tắc 7.3 của lượt này (bảy số đo bị ràng buộc, chỉ vòng sạch)

| số đo | vòng sạch A/B | trung vị A/B % | vòng sạch A/A' | IQR A/A' % | max abs A/A' % | đủ phân giải |
|---|---:|---:|---:|---:|---:|---|
| render:Off | 17 | -0.12 | 14 | -0.51..+0.95 | 2.94 | có |
| render:Counters | 11 | +0.10 | 11 | -1.24..+1.78 | 3.70 | có |
| render:Timings | 13 | +0.20 | 13 | -0.97..+1.08 | 3.32 | có |
| render:GpuTimings | 10 | +0.04 | 10 | -0.42..+1.77 | 4.17 | có |
| vp:render:M0 | 14 | -0.34 | 9 | -1.20..+0.03 | 3.56 | có |
| vp:render:M4 | 13 | +0.01 | 14 | -2.15..-0.46 | 3.39 | không |
| vp:render:M15 | 17 | +0.02 | 17 | -0.31..+0.78 | 2.74 | có |

#### Dòng `khung cuối` (mọi lần chạy)

- Off: `0 primitive, 0 lượt vẽ, 0 pass, 0 byte instance, 0 byte tải lên` ở A, A2, B
- Counters: `60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên` ở A, A2, B
- Timings: `60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên` ở A, A2, B
- GpuTimings: `60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên` ở A, A2, B
- M0: `400 primitive, 1 lượt vẽ, 1 pass, 25600 byte instance` ở A, A2, B
- M4: `524 primitive, 9 lượt vẽ, 5 pass, 33536 byte instance` ở A, A2, B
- M15: `865 primitive, 31 lượt vẽ, 16 pass, 55360 byte instance` ở A, A2, B

```text
FRAME_COUNTERS_SAME=1
```

### Lượt 2: bench-off-2b.log

Metadata (`KIT_META`): MODE `abba`, cấu hình `Off`, A `9e3c9eb0fc1b8178fc10ccb88e52196b19bbdb85`, B `78b0fb4185760d11cb6cd01922e3ea1a68d23440`, công cụ `3c06d7d95ac6b9581c0d8e85ca95a9b580252b6f`, kit `b03e411396a7c7a6041058fb96ea1adab4f33a7bd37a7f62b80d87c3b25e2142` (= kit của parser này), frame_report.rs `2b62ed9705923139d1bb598ef0cd26fa3677beff05e2d93889e145ef119368da`, đầu vào `b279722c55cd489c7fdc1a4503112f52753551ca3dc463943ce9517cc648081b`, 24 vòng.

24 vòng đủ 6 lần chạy (2 A, 2 B, 2 A2); vòng nhiễm: hai lần cùng loại chênh > 3 % (theo số đo) hoặc tải_ngoài >= 1.0 lõi (loadavg thô chỉ báo cáo)
Vòng tải_ngoài >= 1.0 (loại mọi số đo): 0/24

| vòng | tải_ngoài (lõi) | loadavg thô | Δt s | CPU bench (lõi) | busy (lõi) | loại vì tải |
|---:|---:|---:|---:|---:|---:|---|
| 0 | 0.057 | 1.86 | 160.3 | 2.490 | 2.547 | không |
| 1 | 0.061 | 2.33 | 160.9 | 2.492 | 2.554 | không |
| 2 | 0.059 | 2.55 | 160.7 | 2.490 | 2.549 | không |
| 3 | 0.080 | 2.55 | 161.3 | 2.488 | 2.568 | không |
| 4 | 0.072 | 2.47 | 160.9 | 2.489 | 2.561 | không |
| 5 | 0.068 | 2.85 | 159.7 | 2.495 | 2.563 | không |
| 6 | 0.073 | 3.30 | 160.8 | 2.489 | 2.562 | không |
| 7 | 0.065 | 3.30 | 160.9 | 2.486 | 2.551 | không |
| 8 | 0.072 | 2.87 | 160.7 | 2.488 | 2.560 | không |
| 9 | 0.067 | 2.86 | 159.5 | 2.495 | 2.562 | không |
| 10 | 0.070 | 2.49 | 160.3 | 2.491 | 2.561 | không |
| 11 | 0.066 | 2.87 | 158.7 | 2.497 | 2.563 | không |
| 12 | 0.067 | 3.06 | 160.1 | 2.490 | 2.557 | không |
| 13 | 0.069 | 3.06 | 160.2 | 2.489 | 2.558 | không |
| 14 | 0.082 | 2.32 | 160.7 | 2.488 | 2.570 | không |
| 15 | 0.082 | 3.06 | 160.3 | 2.492 | 2.574 | không |
| 16 | 0.087 | 3.06 | 160.0 | 2.495 | 2.581 | không |
| 17 | 0.095 | 2.90 | 160.4 | 2.490 | 2.585 | không |
| 18 | 0.088 | 2.70 | 160.1 | 2.491 | 2.579 | không |
| 19 | 0.100 | 2.70 | 160.9 | 2.490 | 2.589 | không |
| 20 | 0.097 | 2.61 | 159.9 | 2.496 | 2.593 | không |
| 21 | 0.097 | 2.47 | 159.9 | 2.495 | 2.592 | không |
| 22 | 0.103 | 2.83 | 160.3 | 2.490 | 2.594 | không |
| 23 | 0.100 | 2.83 | 159.4 | 2.493 | 2.593 | không |

#### A (nhánh) / B (main), chưa lọc

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 24 | -0.56 | -1.67..+0.95 | -4.72..+2.82 | 9/24 | 31.054 / 31.199 | 0 |
| render:Counters | 24 | +0.41 | -0.42..+1.22 | -3.87..+2.77 | 14/24 | 31.396 / 31.237 | 0 |
| render:Timings | 24 | -0.04 | -1.22..+0.93 | -3.41..+3.62 | 11/24 | 31.376 / 31.320 | 0 |
| render:GpuTimings | 24 | +0.70 | -0.88..+1.49 | -4.10..+4.16 | 13/24 | 29.246 / 29.013 | 0 |
| encode:Timings | 24 | -0.48 | -3.95..+3.09 | -7.21..+11.50 | 11/24 | 2.940 / 2.936 | 0 |
| encode:GpuTimings | 24 | +1.11 | -2.62..+4.35 | -8.01..+15.49 | 16/24 | 2.637 / 2.587 | 0 |
| vp:render:M0 | 24 | -0.22 | -1.03..+1.21 | -3.26..+4.38 | 10/24 | 5.904 / 5.936 | 0 |
| vp:render:M4 | 24 | -0.75 | -1.51..+0.46 | -4.22..+2.83 | 8/24 | 7.106 / 7.148 | 0 |
| vp:render:M15 | 24 | -0.02 | -1.02..+1.12 | -3.10..+4.21 | 12/24 | 11.064 / 11.098 | 0 |
| vp:render95:M0 | 24 | +0.01 | -1.32..+1.64 | -3.78..+6.03 | 12/24 | 7.255 / 7.253 | 0 |
| vp:render95:M4 | 24 | +0.11 | -1.34..+0.90 | -3.28..+2.19 | 13/24 | 8.995 / 8.991 | 0 |
| vp:render95:M15 | 24 | -0.22 | -0.77..+0.68 | -4.27..+4.00 | 11/24 | 13.748 / 13.725 | 0 |
| vp:encode:M0 | 24 | +1.62 | +0.63..+3.41 | -6.59..+6.49 | 19/24 | 0.080 / 0.078 | 0 |
| vp:encode:M4 | 24 | +0.79 | +0.40..+1.19 | -3.44..+3.23 | 19/24 | 0.127 / 0.126 | 0 |
| vp:encode:M15 | 24 | +0.62 | -0.21..+1.04 | -1.41..+2.06 | 15/24 | 0.243 / 0.242 | 0 |

#### A (nhánh) / B (main), đã loại vòng nhiễm

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 15 | -0.15 | -1.15..+0.76 | -4.72..+1.80 | 6/15 | 31.130 / 31.201 | 9 |
| render:Counters | 18 | +0.04 | -0.56..+1.31 | -3.87..+2.77 | 9/18 | 31.514 / 31.292 | 6 |
| render:Timings | 14 | -0.11 | -1.47..+0.68 | -2.58..+3.62 | 5/14 | 31.231 / 31.284 | 10 |
| render:GpuTimings | 15 | +0.81 | -0.54..+1.66 | -4.10..+2.73 | 9/15 | 29.280 / 29.186 | 9 |
| encode:Timings | 4 | -0.07 | -1.74..+1.07 | -4.16..+1.85 | 2/4 | 2.960 / 2.951 | 20 |
| encode:GpuTimings | 2 | -6.48 | -7.25..-5.71 | -8.01..-4.95 | 0/2 | 2.608 / 2.789 | 22 |
| vp:render:M0 | 10 | -0.43 | -1.03..+0.19 | -1.81..+4.38 | 4/10 | 5.896 / 5.940 | 14 |
| vp:render:M4 | 14 | -1.27 | -1.50..-0.51 | -4.22..+0.79 | 3/14 | 7.078 / 7.162 | 10 |
| vp:render:M15 | 16 | -0.18 | -1.02..+0.87 | -2.24..+4.21 | 7/16 | 11.038 / 11.038 | 8 |
| vp:render95:M0 | 14 | -0.42 | -1.41..+0.59 | -3.78..+4.08 | 5/14 | 7.262 / 7.295 | 10 |
| vp:render95:M4 | 13 | +0.68 | -1.26..+1.43 | -1.78..+2.19 | 9/13 | 9.003 / 8.953 | 11 |
| vp:render95:M15 | 15 | -0.19 | -0.67..+0.71 | -2.00..+3.10 | 7/15 | 13.690 / 13.703 | 9 |
| vp:encode:M0 | 9 | +3.23 | +1.27..+3.85 | -1.24..+6.49 | 8/9 | 0.080 / 0.078 | 15 |
| vp:encode:M4 | 21 | +0.79 | +0.40..+1.19 | -1.18..+3.23 | 17/21 | 0.127 / 0.126 | 3 |
| vp:encode:M15 | 23 | +0.62 | -0.20..+1.04 | -1.02..+2.06 | 15/23 | 0.243 / 0.242 | 1 |

#### A / A' (sàn nhiễu A/A), chưa lọc

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 24 | -0.18 | -1.58..+0.98 | -3.65..+3.22 | 12/24 | 31.054 / 31.197 | 0 |
| render:Counters | 24 | +0.39 | -0.36..+1.26 | -3.30..+3.57 | 16/24 | 31.396 / 31.349 | 0 |
| render:Timings | 24 | -0.72 | -1.66..+0.42 | -5.03..+2.12 | 10/24 | 31.376 / 31.628 | 0 |
| render:GpuTimings | 24 | +0.31 | -1.36..+1.57 | -4.77..+3.58 | 14/24 | 29.246 / 29.212 | 0 |
| encode:Timings | 24 | -2.55 | -5.68..+1.74 | -11.87..+8.02 | 9/24 | 2.940 / 3.024 | 0 |
| encode:GpuTimings | 24 | +1.16 | -3.23..+4.57 | -11.03..+9.12 | 14/24 | 2.637 / 2.624 | 0 |
| vp:render:M0 | 24 | -0.23 | -0.60..+0.68 | -3.44..+2.58 | 9/24 | 5.904 / 5.925 | 0 |
| vp:render:M4 | 24 | -0.36 | -1.33..+0.81 | -3.47..+4.52 | 11/24 | 7.106 / 7.129 | 0 |
| vp:render:M15 | 24 | -0.25 | -1.26..+0.90 | -2.06..+3.08 | 11/24 | 11.064 / 11.095 | 0 |
| vp:render95:M0 | 24 | -0.78 | -1.08..+0.70 | -4.88..+2.58 | 10/24 | 7.255 / 7.292 | 0 |
| vp:render95:M4 | 24 | +0.06 | -0.75..+0.79 | -2.53..+4.36 | 12/24 | 8.995 / 9.006 | 0 |
| vp:render95:M15 | 24 | -0.24 | -0.62..+1.00 | -3.79..+2.69 | 11/24 | 13.748 / 13.730 | 0 |
| vp:encode:M0 | 24 | +0.63 | -1.24..+1.89 | -3.70..+5.13 | 13/24 | 0.080 / 0.080 | 0 |
| vp:encode:M4 | 24 | +0.00 | -0.79..+0.79 | -2.35..+1.60 | 11/24 | 0.127 / 0.127 | 0 |
| vp:encode:M15 | 24 | -0.10 | -0.52..+0.88 | -1.43..+1.65 | 11/24 | 0.243 / 0.243 | 0 |

#### A / A' (sàn nhiễu A/A), đã loại vòng nhiễm

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 17 | +0.40 | -1.27..+1.13 | -2.97..+3.22 | 9/17 | 31.104 / 31.158 | 7 |
| render:Counters | 20 | +0.39 | -0.28..+1.26 | -2.72..+3.57 | 14/20 | 31.396 / 31.310 | 4 |
| render:Timings | 13 | -0.88 | -1.67..+0.37 | -5.03..+2.05 | 4/13 | 31.450 / 31.651 | 11 |
| render:GpuTimings | 17 | +0.55 | -1.30..+2.30 | -4.77..+3.58 | 10/17 | 29.168 / 29.178 | 7 |
| encode:Timings | 4 | -2.08 | -4.59..+0.17 | -9.57..+4.36 | 1/4 | 2.976 / 3.075 | 20 |
| encode:GpuTimings | 2 | +0.27 | -0.98..+1.52 | -2.22..+2.77 | 1/2 | 2.586 / 2.580 | 22 |
| vp:render:M0 | 11 | +0.67 | -0.41..+0.95 | -2.58..+2.58 | 7/11 | 5.905 / 5.916 | 13 |
| vp:render:M4 | 15 | +0.05 | -1.34..+0.85 | -3.24..+2.41 | 8/15 | 7.086 / 7.109 | 9 |
| vp:render:M15 | 19 | -0.30 | -1.16..+0.25 | -2.06..+3.08 | 8/19 | 11.053 / 11.093 | 5 |
| vp:render95:M0 | 11 | -0.02 | -0.98..+1.22 | -4.46..+2.45 | 5/11 | 7.255 / 7.295 | 13 |
| vp:render95:M4 | 14 | +0.14 | -0.80..+1.01 | -2.53..+2.10 | 7/14 | 8.995 / 9.006 | 10 |
| vp:render95:M15 | 20 | -0.24 | -0.62..+0.98 | -3.79..+2.69 | 9/20 | 13.724 / 13.730 | 4 |
| vp:encode:M0 | 10 | +1.89 | +0.79..+2.54 | -3.70..+5.13 | 8/10 | 0.081 / 0.079 | 14 |
| vp:encode:M4 | 21 | +0.39 | -0.39..+0.79 | -2.35..+1.60 | 11/21 | 0.127 / 0.127 | 3 |
| vp:encode:M15 | 24 | -0.10 | -0.52..+0.88 | -1.43..+1.65 | 11/24 | 0.243 / 0.243 | 0 |

#### Quy tắc 7.3 của lượt này (bảy số đo bị ràng buộc, chỉ vòng sạch)

| số đo | vòng sạch A/B | trung vị A/B % | vòng sạch A/A' | IQR A/A' % | max abs A/A' % | đủ phân giải |
|---|---:|---:|---:|---:|---:|---|
| render:Off | 15 | -0.15 | 17 | -1.27..+1.13 | 3.22 | có |
| render:Counters | 18 | +0.04 | 20 | -0.28..+1.26 | 3.57 | có |
| render:Timings | 14 | -0.11 | 13 | -1.67..+0.37 | 5.03 | có |
| render:GpuTimings | 15 | +0.81 | 17 | -1.30..+2.30 | 4.77 | không |
| vp:render:M0 | 10 | -0.43 | 11 | -0.41..+0.95 | 2.58 | có |
| vp:render:M4 | 14 | -1.27 | 15 | -1.34..+0.85 | 3.24 | có |
| vp:render:M15 | 16 | -0.18 | 19 | -1.16..+0.25 | 3.08 | có |

#### Dòng `khung cuối` (mọi lần chạy)

- Off: `0 primitive, 0 lượt vẽ, 0 pass, 0 byte instance, 0 byte tải lên` ở A, A2, B
- Counters: `60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên` ở A, A2, B
- Timings: `60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên` ở A, A2, B
- GpuTimings: `60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên` ở A, A2, B
- M0: `400 primitive, 1 lượt vẽ, 1 pass, 25600 byte instance` ở A, A2, B
- M4: `524 primitive, 9 lượt vẽ, 5 pass, 33536 byte instance` ở A, A2, B
- M15: `865 primitive, 31 lượt vẽ, 16 pass, 55360 byte instance` ở A, A2, B

```text
FRAME_COUNTERS_SAME=1
```

### Kết luận theo WP-MSAA 7.3 (hai lượt, cấu hình `Off`)

| số đo | lượt 1: trung vị A/B % | lượt 1 đủ phân giải | lượt 2: trung vị A/B % | lượt 2 đủ phân giải | kết luận |
|---|---:|---|---:|---|---|
| render:Off | -0.12 | có | -0.15 | có | ĐẠT |
| render:Counters | +0.10 | có | +0.04 | có | ĐẠT |
| render:Timings | +0.20 | có | -0.11 | có | ĐẠT |
| render:GpuTimings | +0.04 | có | +0.81 | không | CHƯA ĐỦ DỮ LIỆU |
| vp:render:M0 | -0.34 | có | -0.43 | có | ĐẠT |
| vp:render:M4 | +0.01 | không | -1.27 | có | CHƯA ĐỦ DỮ LIỆU |
| vp:render:M15 | +0.02 | có | -0.18 | có | ĐẠT |

```text
VERDICT_KEY render:Off=ĐẠT
VERDICT_KEY render:Counters=ĐẠT
VERDICT_KEY render:Timings=ĐẠT
VERDICT_KEY render:GpuTimings=CHƯA ĐỦ DỮ LIỆU
VERDICT_KEY vp:render:M0=ĐẠT
VERDICT_KEY vp:render:M4=CHƯA ĐỦ DỮ LIỆU
VERDICT_KEY vp:render:M15=ĐẠT
VERDICT=CHƯA ĐỦ DỮ LIỆU
```

### Đầu ra `Auto` (`parse.py --verdict-one bench-auto-1.log --rounds 24`)

Metadata (`KIT_META`): MODE `abba`, cấu hình `Auto`, A `9e3c9eb0fc1b8178fc10ccb88e52196b19bbdb85`, B `78b0fb4185760d11cb6cd01922e3ea1a68d23440`, công cụ `3c06d7d95ac6b9581c0d8e85ca95a9b580252b6f`, kit `b03e411396a7c7a6041058fb96ea1adab4f33a7bd37a7f62b80d87c3b25e2142` (= kit của parser này), frame_report.rs `187b21f671bace622f031b89b7ef3d9c832dd2ed3a3abc20d4f7ca347ac2a790`, đầu vào `2aab18dc42bb113cd901fedd597485d8b33ec5dee6738aa3a72f4f87828a627c`, 24 vòng.

24 vòng đủ 6 lần chạy (2 A, 2 B, 2 A2); vòng nhiễm: hai lần cùng loại chênh > 3 % (theo số đo) hoặc tải_ngoài >= 1.0 lõi (loadavg thô chỉ báo cáo)
Vòng tải_ngoài >= 1.0 (loại mọi số đo): 0/24

| vòng | tải_ngoài (lõi) | loadavg thô | Δt s | CPU bench (lõi) | busy (lõi) | loại vì tải |
|---:|---:|---:|---:|---:|---:|---|
| 0 | 0.083 | 1.89 | 160.2 | 2.490 | 2.574 | không |
| 1 | 0.083 | 2.82 | 160.0 | 2.489 | 2.573 | không |
| 2 | 0.079 | 2.82 | 160.3 | 2.491 | 2.570 | không |
| 3 | 0.086 | 2.94 | 160.0 | 2.495 | 2.581 | không |
| 4 | 0.079 | 2.94 | 162.7 | 2.474 | 2.553 | không |
| 5 | 0.086 | 2.60 | 160.0 | 2.492 | 2.577 | không |
| 6 | 0.078 | 2.60 | 160.6 | 2.492 | 2.570 | không |
| 7 | 0.101 | 2.80 | 160.5 | 2.488 | 2.589 | không |
| 8 | 0.113 | 2.80 | 160.1 | 2.490 | 2.603 | không |
| 9 | 0.095 | 2.74 | 160.2 | 2.489 | 2.584 | không |
| 10 | 0.110 | 2.86 | 161.2 | 2.485 | 2.595 | không |
| 11 | 0.117 | 2.86 | 161.2 | 2.487 | 2.604 | không |
| 12 | 0.117 | 2.88 | 160.6 | 2.486 | 2.603 | không |
| 13 | 0.128 | 2.88 | 161.0 | 2.482 | 2.610 | không |
| 14 | 0.118 | 2.72 | 163.0 | 2.472 | 2.590 | không |
| 15 | 0.134 | 3.21 | 160.6 | 2.487 | 2.621 | không |
| 16 | 0.155 | 3.21 | 160.3 | 2.492 | 2.647 | không |
| 17 | 0.135 | 3.42 | 161.4 | 2.486 | 2.621 | không |
| 18 | 0.169 | 3.42 | 160.9 | 2.489 | 2.658 | không |
| 19 | 0.159 | 2.86 | 159.6 | 2.494 | 2.653 | không |
| 20 | 0.174 | 2.71 | 159.7 | 2.491 | 2.665 | không |
| 21 | 0.165 | 2.71 | 161.6 | 2.485 | 2.650 | không |
| 22 | 0.159 | 2.58 | 161.7 | 2.484 | 2.643 | không |
| 23 | 0.166 | 2.74 | 161.4 | 2.483 | 2.648 | không |

#### A (nhánh) / B (main), chưa lọc

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 24 | -0.22 | -1.45..+0.92 | -7.56..+4.59 | 11/24 | 31.114 / 31.098 | 0 |
| render:Counters | 24 | -0.52 | -1.22..+0.84 | -7.48..+3.73 | 9/24 | 31.433 / 31.500 | 0 |
| render:Timings | 24 | -0.44 | -1.92..+1.19 | -8.83..+2.85 | 10/24 | 31.539 / 31.368 | 0 |
| render:GpuTimings | 24 | -0.01 | -0.98..+1.91 | -6.85..+4.25 | 11/24 | 29.188 / 29.076 | 0 |
| encode:Timings | 24 | +1.42 | -2.19..+4.17 | -12.97..+11.82 | 13/24 | 2.977 / 2.934 | 0 |
| encode:GpuTimings | 24 | +2.54 | -0.98..+5.11 | -13.21..+12.83 | 16/24 | 2.650 / 2.632 | 0 |
| vp:render:M0 | 24 | -0.08 | -1.23..+1.99 | -3.86..+4.49 | 12/24 | 5.955 / 5.940 | 0 |
| vp:render:M4 | 24 | -0.03 | -1.55..+0.89 | -2.74..+3.75 | 12/24 | 7.116 / 7.139 | 0 |
| vp:render:M15 | 24 | -0.07 | -0.48..+2.19 | -3.25..+3.98 | 11/24 | 11.144 / 11.102 | 0 |
| vp:render95:M0 | 24 | +0.97 | -1.62..+1.95 | -4.93..+5.83 | 13/24 | 7.291 / 7.248 | 0 |
| vp:render95:M4 | 24 | -0.61 | -1.58..+0.77 | -2.73..+2.32 | 9/24 | 8.981 / 9.040 | 0 |
| vp:render95:M15 | 24 | -0.16 | -0.81..+0.61 | -2.08..+3.28 | 9/24 | 13.748 / 13.735 | 0 |
| vp:encode:M0 | 24 | +2.25 | +0.31..+3.23 | -3.66..+6.41 | 18/24 | 0.080 / 0.078 | 0 |
| vp:encode:M4 | 24 | +0.80 | -0.10..+2.19 | -1.18..+3.97 | 15/24 | 0.128 / 0.126 | 0 |
| vp:encode:M15 | 24 | +0.72 | +0.21..+1.50 | -0.41..+3.31 | 21/24 | 0.245 / 0.243 | 0 |

#### A (nhánh) / B (main), đã loại vòng nhiễm

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 13 | -0.69 | -2.00..+0.45 | -3.03..+1.43 | 4/13 | 30.956 / 31.170 | 11 |
| render:Counters | 12 | -0.04 | -0.63..+1.51 | -1.93..+3.73 | 6/12 | 31.504 / 31.388 | 12 |
| render:Timings | 11 | -0.53 | -1.93..+1.00 | -2.30..+1.65 | 4/11 | 31.600 / 31.444 | 13 |
| render:GpuTimings | 10 | -0.01 | -0.73..+0.85 | -5.40..+3.15 | 4/10 | 29.186 / 29.111 | 14 |
| encode:Timings | 2 | -2.20 | -2.69..-1.72 | -3.18..-1.23 | 0/2 | 2.876 / 2.940 | 22 |
| encode:GpuTimings | 3 | +7.93 | +6.43..+7.97 | +4.93..+8.02 | 3/3 | 2.776 / 2.570 | 21 |
| vp:render:M0 | 13 | +0.31 | -1.56..+2.09 | -3.86..+4.14 | 7/13 | 5.920 / 5.920 | 11 |
| vp:render:M4 | 11 | +0.24 | -0.55..+0.69 | -2.46..+3.31 | 7/11 | 7.129 / 7.075 | 13 |
| vp:render:M15 | 20 | -0.11 | -0.58..+2.19 | -3.25..+3.98 | 8/20 | 11.109 / 11.100 | 4 |
| vp:render95:M0 | 12 | +1.43 | -0.78..+1.95 | -1.52..+3.50 | 8/12 | 7.319 / 7.248 | 12 |
| vp:render95:M4 | 16 | -0.40 | -1.05..+0.77 | -2.63..+1.78 | 7/16 | 8.981 / 9.008 | 8 |
| vp:render95:M15 | 19 | -0.03 | -0.56..+0.75 | -2.08..+3.28 | 8/19 | 13.749 / 13.732 | 5 |
| vp:encode:M0 | 10 | +0.96 | -0.31..+2.41 | -1.27..+3.23 | 7/10 | 0.080 / 0.079 | 14 |
| vp:encode:M4 | 14 | +0.80 | +0.00..+2.59 | -0.39..+3.21 | 9/14 | 0.128 / 0.126 | 10 |
| vp:encode:M15 | 22 | +0.72 | +0.21..+1.60 | -0.41..+3.31 | 19/22 | 0.245 / 0.242 | 2 |

#### A / A' (sàn nhiễu A/A), chưa lọc

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 24 | -0.50 | -1.07..+0.20 | -4.09..+2.32 | 7/24 | 31.114 / 31.099 | 0 |
| render:Counters | 24 | -0.33 | -1.49..+0.85 | -4.77..+3.68 | 9/24 | 31.433 / 31.630 | 0 |
| render:Timings | 24 | -0.28 | -1.81..+1.73 | -3.78..+3.55 | 11/24 | 31.539 / 31.558 | 0 |
| render:GpuTimings | 24 | -0.14 | -1.19..+1.23 | -4.40..+4.22 | 11/24 | 29.188 / 29.390 | 0 |
| encode:Timings | 24 | -0.11 | -3.57..+4.20 | -10.38..+9.93 | 12/24 | 2.977 / 2.979 | 0 |
| encode:GpuTimings | 24 | -0.05 | -1.97..+3.29 | -6.86..+5.75 | 12/24 | 2.650 / 2.640 | 0 |
| vp:render:M0 | 24 | +0.80 | -0.76..+1.69 | -4.12..+4.43 | 13/24 | 5.955 / 5.928 | 0 |
| vp:render:M4 | 24 | +0.05 | -1.59..+0.75 | -3.22..+2.69 | 12/24 | 7.116 / 7.157 | 0 |
| vp:render:M15 | 24 | +0.75 | -0.67..+1.69 | -3.07..+3.54 | 17/24 | 11.144 / 11.094 | 0 |
| vp:render95:M0 | 24 | +0.60 | -1.06..+1.50 | -4.24..+2.19 | 13/24 | 7.291 / 7.284 | 0 |
| vp:render95:M4 | 24 | -0.56 | -1.16..+0.06 | -3.97..+1.56 | 7/24 | 8.981 / 9.044 | 0 |
| vp:render95:M15 | 24 | -0.24 | -0.65..+1.33 | -1.70..+3.15 | 10/24 | 13.748 / 13.712 | 0 |
| vp:encode:M0 | 24 | -0.92 | -1.87..+1.26 | -3.73..+2.47 | 10/24 | 0.080 / 0.081 | 0 |
| vp:encode:M4 | 24 | -0.20 | -0.98..+0.49 | -2.69..+1.58 | 7/24 | 0.128 / 0.128 | 0 |
| vp:encode:M15 | 24 | +0.10 | -0.46..+1.23 | -2.02..+2.06 | 12/24 | 0.245 / 0.245 | 0 |

#### A / A' (sàn nhiễu A/A), đã loại vòng nhiễm

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |
|---|---:|---:|---:|---:|---:|---:|---:|
| render:Off | 11 | -1.20 | -1.85..-0.69 | -4.09..+2.27 | 2/11 | 30.678 / 31.088 | 13 |
| render:Counters | 19 | -0.34 | -1.68..+0.89 | -4.77..+3.68 | 8/19 | 31.377 / 31.693 | 5 |
| render:Timings | 11 | +0.09 | -1.21..+1.82 | -3.78..+3.35 | 7/11 | 31.629 / 31.489 | 13 |
| render:GpuTimings | 10 | +0.53 | -0.86..+2.21 | -2.78..+4.22 | 5/10 | 29.186 / 28.942 | 14 |
| encode:Timings | 1 | +1.65 | +1.65..+1.65 | +1.65..+1.65 | 1/1 | 2.934 / 2.886 | 23 |
| encode:GpuTimings | 5 | +3.41 | +1.53..+3.60 | +0.06..+5.75 | 5/5 | 2.764 / 2.625 | 19 |
| vp:render:M0 | 10 | -0.18 | -0.94..+1.28 | -4.12..+2.86 | 4/10 | 5.918 / 5.908 | 14 |
| vp:render:M4 | 11 | -0.04 | -1.32..+0.60 | -2.91..+1.38 | 5/11 | 7.115 / 7.150 | 13 |
| vp:render:M15 | 18 | +0.78 | -0.28..+1.90 | -3.07..+3.54 | 13/18 | 11.144 / 11.063 | 6 |
| vp:render95:M0 | 11 | -0.35 | -1.15..+1.25 | -4.24..+2.18 | 5/11 | 7.271 / 7.309 | 13 |
| vp:render95:M4 | 13 | -0.60 | -1.65..+0.04 | -3.97..+0.36 | 4/13 | 8.963 / 9.012 | 11 |
| vp:render95:M15 | 18 | -0.24 | -0.91..+1.11 | -1.70..+1.88 | 7/18 | 13.724 / 13.716 | 6 |
| vp:encode:M0 | 13 | -1.22 | -1.86..+1.27 | -3.73..+2.47 | 5/13 | 0.080 / 0.081 | 11 |
| vp:encode:M4 | 20 | -0.20 | -1.66..+0.10 | -2.69..+1.58 | 5/20 | 0.127 / 0.128 | 4 |
| vp:encode:M15 | 23 | +0.20 | -0.51..+1.23 | -2.02..+2.06 | 12/23 | 0.245 / 0.245 | 1 |

#### Quy tắc 7.3 của lượt này (bảy số đo bị ràng buộc, chỉ vòng sạch)

| số đo | vòng sạch A/B | trung vị A/B % | vòng sạch A/A' | IQR A/A' % | max abs A/A' % | đủ phân giải |
|---|---:|---:|---:|---:|---:|---|
| render:Off | 13 | -0.69 | 11 | -1.85..-0.69 | 4.09 | có |
| render:Counters | 12 | -0.04 | 19 | -1.68..+0.89 | 4.77 | có |
| render:Timings | 11 | -0.53 | 11 | -1.21..+1.82 | 3.78 | có |
| render:GpuTimings | 10 | -0.01 | 10 | -0.86..+2.21 | 4.22 | không |
| vp:render:M0 | 13 | +0.31 | 10 | -0.94..+1.28 | 4.12 | có |
| vp:render:M4 | 11 | +0.24 | 11 | -1.32..+0.60 | 2.91 | có |
| vp:render:M15 | 20 | -0.11 | 18 | -0.28..+1.90 | 3.54 | có |

#### Dòng `khung cuối` (mọi lần chạy)

- Off: `0 primitive, 0 lượt vẽ, 0 pass, 0 byte instance, 0 byte tải lên` ở A, A2, B
- Counters: `60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên` ở A, A2, B
- Timings: `60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên` ở A, A2, B
- GpuTimings: `60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên` ở A, A2, B
- M0: `400 primitive, 1 lượt vẽ, 1 pass, 25600 byte instance` ở A, A2, B
- M4: `524 primitive, 9 lượt vẽ, 5 pass, 33536 byte instance` ở A, A2, B
- M15: `865 primitive, 31 lượt vẽ, 16 pass, 55360 byte instance` ở A, A2, B

```text
FRAME_COUNTERS_SAME=1
```

### Kết luận một lượt (lượt cấu hình `Auto`, I-P1 về thời gian; đăng ký b9)

| số đo | trung vị A/B % | đủ phân giải | kết luận |
|---|---:|---|---|
| render:Off | -0.69 | có | ĐẠT |
| render:Counters | -0.04 | có | ĐẠT |
| render:Timings | -0.53 | có | ĐẠT |
| render:GpuTimings | -0.01 | không | CHƯA ĐỦ DỮ LIỆU |
| vp:render:M0 | +0.31 | có | ĐẠT |
| vp:render:M4 | +0.24 | có | ĐẠT |
| vp:render:M15 | -0.11 | có | ĐẠT |

```text
VERDICT_ONE_KEY render:Off=ĐẠT
VERDICT_ONE_KEY render:Counters=ĐẠT
VERDICT_ONE_KEY render:Timings=ĐẠT
VERDICT_ONE_KEY render:GpuTimings=CHƯA ĐỦ DỮ LIỆU
VERDICT_ONE_KEY vp:render:M0=ĐẠT
VERDICT_ONE_KEY vp:render:M4=ĐẠT
VERDICT_ONE_KEY vp:render:M15=ĐẠT
VERDICT_ONE=CHƯA ĐỦ DỮ LIỆU
```

## Số thô ABBA `Off` lượt 1 (`path-b9-off1`, `parse.py --rows`)

### Số thô (ms) từng lần chạy

| vòng | thứ tự | tải_ngoài | loadavg | lần | render:Off | render:Counters | render:Timings | render:GpuTimings | encode:Timings | encode:GpuTimings | vp:render:M0 | vp:render:M4 | vp:render:M15 | vp:render95:M0 | vp:render95:M4 | vp:render95:M15 | vp:encode:M0 | vp:encode:M4 | vp:encode:M15 |
|---|---|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 | A2,A,B,B,A,A2 | 0.037 | 2.63 | A1 | 31.247 | 31.260 | 31.400 | 29.160 | 3.009 | 2.757 | 5.864 | 7.168 | 11.085 | 7.168 | 9.047 | 13.764 | 0.078 | 0.128 | 0.243 |
| 0 | A2,A,B,B,A,A2 | 0.037 | 2.63 | A2 | 30.583 | 31.804 | 30.757 | 29.579 | 2.749 | 2.741 | 5.714 | 7.154 | 11.153 | 7.416 | 9.059 | 13.574 | 0.078 | 0.125 | 0.243 |
| 0 | A2,A,B,B,A,A2 | 0.037 | 2.63 | B1 | 31.348 | 31.639 | 31.825 | 29.006 | 2.898 | 2.541 | 5.827 | 7.053 | 10.984 | 7.138 | 8.920 | 13.666 | 0.078 | 0.126 | 0.240 |
| 0 | A2,A,B,B,A,A2 | 0.037 | 2.63 | B2 | 31.812 | 31.991 | 31.365 | 29.664 | 2.731 | 2.726 | 5.948 | 7.216 | 11.051 | 7.405 | 9.069 | 13.698 | 0.078 | 0.128 | 0.243 |
| 0 | A2,A,B,B,A,A2 | 0.037 | 2.63 | A21 | 30.752 | 29.872 | 31.110 | 28.327 | 2.743 | 2.627 | 5.975 | 7.161 | 11.146 | 7.288 | 9.111 | 13.636 | 0.078 | 0.128 | 0.245 |
| 0 | A2,A,B,B,A,A2 | 0.037 | 2.63 | A22 | 30.851 | 31.835 | 31.217 | 29.862 | 2.764 | 2.602 | 5.833 | 6.929 | 10.939 | 7.228 | 9.009 | 13.713 | 0.077 | 0.124 | 0.246 |
| 1 | A2,B,A,A,B,A2 | 0.034 | 2.63 | A1 | 32.100 | 30.923 | 32.650 | 29.809 | 3.289 | 2.721 | 5.755 | 7.156 | 11.114 | 7.199 | 9.025 | 13.961 | 0.077 | 0.126 | 0.246 |
| 1 | A2,B,A,A,B,A2 | 0.034 | 2.63 | A2 | 30.728 | 31.582 | 32.167 | 29.657 | 3.282 | 2.866 | 6.080 | 7.112 | 11.116 | 7.184 | 9.055 | 13.816 | 0.078 | 0.126 | 0.245 |
| 1 | A2,B,A,A,B,A2 | 0.034 | 2.63 | B1 | 31.168 | 31.544 | 31.528 | 29.295 | 2.852 | 2.700 | 6.056 | 7.282 | 11.044 | 7.353 | 9.107 | 13.690 | 0.080 | 0.127 | 0.241 |
| 1 | A2,B,A,A,B,A2 | 0.034 | 2.63 | B2 | 31.193 | 31.520 | 31.515 | 29.490 | 2.934 | 2.709 | 5.881 | 7.222 | 10.975 | 7.294 | 9.083 | 13.696 | 0.077 | 0.126 | 0.241 |
| 1 | A2,B,A,A,B,A2 | 0.034 | 2.63 | A21 | 37.251 | 37.185 | 37.686 | 34.122 | 3.465 | 3.162 | 5.669 | 7.013 | 11.202 | 7.289 | 8.831 | 13.709 | 0.080 | 0.126 | 0.244 |
| 1 | A2,B,A,A,B,A2 | 0.034 | 2.63 | A22 | 30.667 | 32.260 | 31.158 | 28.743 | 2.887 | 2.301 | 5.953 | 7.108 | 10.801 | 7.257 | 8.865 | 13.689 | 0.080 | 0.127 | 0.240 |
| 2 | A,A2,B,B,A2,A | 0.033 | 2.60 | A1 | 30.253 | 30.637 | 30.962 | 29.166 | 3.114 | 2.469 | 6.054 | 7.130 | 11.175 | 7.425 | 9.047 | 13.763 | 0.078 | 0.127 | 0.243 |
| 2 | A,A2,B,B,A2,A | 0.033 | 2.60 | A2 | 31.794 | 32.017 | 31.396 | 30.119 | 2.702 | 2.956 | 5.840 | 7.147 | 11.225 | 7.031 | 9.109 | 14.032 | 0.077 | 0.127 | 0.246 |
| 2 | A,A2,B,B,A2,A | 0.033 | 2.60 | B1 | 30.995 | 30.463 | 30.503 | 28.314 | 2.879 | 2.540 | 5.731 | 7.322 | 11.005 | 6.950 | 9.116 | 13.616 | 0.076 | 0.126 | 0.241 |
| 2 | A,A2,B,B,A2,A | 0.033 | 2.60 | B2 | 31.481 | 31.586 | 31.964 | 28.655 | 3.021 | 2.424 | 5.646 | 6.993 | 11.003 | 7.118 | 8.879 | 13.576 | 0.078 | 0.125 | 0.242 |
| 2 | A,A2,B,B,A2,A | 0.033 | 2.60 | A21 | 30.677 | 31.928 | 31.246 | 29.115 | 2.847 | 2.481 | 5.761 | 7.176 | 11.255 | 7.191 | 8.995 | 13.769 | 0.079 | 0.126 | 0.242 |
| 2 | A,A2,B,B,A2,A | 0.033 | 2.60 | A22 | 31.048 | 31.331 | 31.931 | 29.805 | 3.190 | 2.615 | 5.879 | 6.943 | 11.261 | 7.222 | 8.964 | 13.878 | 0.077 | 0.127 | 0.244 |
| 3 | B,A2,A,A,A2,B | 0.039 | 2.73 | A1 | 30.689 | 31.013 | 30.365 | 28.646 | 2.455 | 2.594 | 5.941 | 7.137 | 11.188 | 7.275 | 9.053 | 13.769 | 0.077 | 0.126 | 0.243 |
| 3 | B,A2,A,A,A2,B | 0.039 | 2.73 | A2 | 31.183 | 30.897 | 31.474 | 29.491 | 2.953 | 2.750 | 5.787 | 7.232 | 11.347 | 7.322 | 9.116 | 13.977 | 0.080 | 0.126 | 0.243 |
| 3 | B,A2,A,A,A2,B | 0.039 | 2.73 | B1 | 31.931 | 31.347 | 31.680 | 29.632 | 3.098 | 2.725 | 5.807 | 7.229 | 11.340 | 7.176 | 9.007 | 13.965 | 0.077 | 0.126 | 0.242 |
| 3 | B,A2,A,A,A2,B | 0.039 | 2.73 | B2 | 30.590 | 30.505 | 30.697 | 28.079 | 2.855 | 2.562 | 5.862 | 7.102 | 11.312 | 7.233 | 9.035 | 13.939 | 0.080 | 0.125 | 0.242 |
| 3 | B,A2,A,A,A2,B | 0.039 | 2.73 | A21 | 31.203 | 31.657 | 31.465 | 29.237 | 2.962 | 2.596 | 6.149 | 7.080 | 11.010 | 7.320 | 8.793 | 13.651 | 0.081 | 0.128 | 0.244 |
| 3 | B,A2,A,A,A2,B | 0.039 | 2.73 | A22 | 30.822 | 32.319 | 30.706 | 29.186 | 2.719 | 2.695 | 5.851 | 7.084 | 11.165 | 7.332 | 8.864 | 13.782 | 0.081 | 0.126 | 0.244 |
| 4 | A,B,A2,A2,B,A | 0.037 | 2.73 | A1 | 31.436 | 31.947 | 31.423 | 29.187 | 2.981 | 2.782 | 5.957 | 7.030 | 11.198 | 7.453 | 9.072 | 13.783 | 0.082 | 0.129 | 0.246 |
| 4 | A,B,A2,A2,B,A | 0.037 | 2.73 | A2 | 31.252 | 31.463 | 31.756 | 28.951 | 2.987 | 2.519 | 6.116 | 6.933 | 11.407 | 7.621 | 8.963 | 13.872 | 0.080 | 0.126 | 0.244 |
| 4 | A,B,A2,A2,B,A | 0.037 | 2.73 | B1 | 31.313 | 31.167 | 31.923 | 29.399 | 3.093 | 2.741 | 5.823 | 7.195 | 11.215 | 7.324 | 9.187 | 13.696 | 0.078 | 0.126 | 0.243 |
| 4 | A,B,A2,A2,B,A | 0.037 | 2.73 | B2 | 30.669 | 30.843 | 31.267 | 28.576 | 3.158 | 2.684 | 5.922 | 7.188 | 10.949 | 7.524 | 8.925 | 13.480 | 0.076 | 0.125 | 0.243 |
| 4 | A,B,A2,A2,B,A | 0.037 | 2.73 | A21 | 30.405 | 31.108 | 31.970 | 28.739 | 2.878 | 2.694 | 5.860 | 7.166 | 11.122 | 7.326 | 9.082 | 13.749 | 0.078 | 0.129 | 0.243 |
| 4 | A,B,A2,A2,B,A | 0.037 | 2.73 | A22 | 31.586 | 31.140 | 31.501 | 28.697 | 2.960 | 2.566 | 5.832 | 7.103 | 11.189 | 7.046 | 9.034 | 13.400 | 0.082 | 0.128 | 0.242 |
| 5 | B,A,A2,A2,A,B | 0.044 | 2.46 | A1 | 32.022 | 32.036 | 31.780 | 29.689 | 3.047 | 2.724 | 5.933 | 6.902 | 11.077 | 7.347 | 8.863 | 13.816 | 0.084 | 0.128 | 0.244 |
| 5 | B,A,A2,A2,A,B | 0.044 | 2.46 | A2 | 31.248 | 31.382 | 31.526 | 29.651 | 2.962 | 2.651 | 5.863 | 7.337 | 11.200 | 6.846 | 9.132 | 13.801 | 0.077 | 0.127 | 0.241 |
| 5 | B,A,A2,A2,A,B | 0.044 | 2.46 | B1 | 31.494 | 31.284 | 31.963 | 29.648 | 3.061 | 2.748 | 6.019 | 7.198 | 11.250 | 7.123 | 9.004 | 13.725 | 0.079 | 0.126 | 0.243 |
| 5 | B,A,A2,A2,A,B | 0.044 | 2.46 | B2 | 31.595 | 31.607 | 31.675 | 28.914 | 2.915 | 2.618 | 5.949 | 7.191 | 11.031 | 7.330 | 9.041 | 13.733 | 0.080 | 0.127 | 0.244 |
| 5 | B,A,A2,A2,A,B | 0.044 | 2.46 | A21 | 31.210 | 32.154 | 31.839 | 29.118 | 2.989 | 2.590 | 6.094 | 7.063 | 10.977 | 7.412 | 9.010 | 13.978 | 0.080 | 0.128 | 0.246 |
| 5 | B,A,A2,A2,A,B | 0.044 | 2.46 | A22 | 31.300 | 31.560 | 30.954 | 29.095 | 2.807 | 2.560 | 6.085 | 7.419 | 11.184 | 7.438 | 9.107 | 13.743 | 0.081 | 0.130 | 0.240 |
| 6 | A2,A,B,B,A,A2 | 0.044 | 2.39 | A1 | 30.428 | 30.737 | 30.787 | 29.689 | 3.082 | 2.786 | 5.995 | 7.106 | 11.259 | 7.377 | 9.196 | 13.744 | 0.082 | 0.127 | 0.243 |
| 6 | A2,A,B,B,A,A2 | 0.044 | 2.39 | A2 | 30.003 | 31.356 | 31.128 | 28.129 | 2.996 | 2.609 | 5.867 | 7.091 | 11.005 | 7.212 | 9.090 | 13.604 | 0.080 | 0.130 | 0.246 |
| 6 | A2,A,B,B,A,A2 | 0.044 | 2.39 | B1 | 31.649 | 30.760 | 32.179 | 29.362 | 3.068 | 2.522 | 5.919 | 7.138 | 11.369 | 7.136 | 8.860 | 13.701 | 0.078 | 0.125 | 0.240 |
| 6 | A2,A,B,B,A,A2 | 0.044 | 2.39 | B2 | 31.529 | 31.036 | 31.668 | 29.462 | 3.131 | 2.522 | 5.952 | 7.120 | 11.180 | 7.220 | 8.843 | 13.547 | 0.078 | 0.127 | 0.241 |
| 6 | A2,A,B,B,A,A2 | 0.044 | 2.39 | A21 | 30.545 | 30.990 | 31.266 | 29.007 | 2.868 | 2.637 | 5.949 | 7.236 | 11.199 | 7.566 | 9.002 | 13.916 | 0.079 | 0.129 | 0.249 |
| 6 | A2,A,B,B,A,A2 | 0.044 | 2.39 | A22 | 31.644 | 32.236 | 32.259 | 30.669 | 3.044 | 2.834 | 5.965 | 7.105 | 11.206 | 7.497 | 9.021 | 13.416 | 0.079 | 0.126 | 0.240 |
| 7 | A2,B,A,A,B,A2 | 0.032 | 2.57 | A1 | 30.634 | 31.569 | 31.332 | 28.455 | 2.974 | 2.389 | 5.970 | 6.965 | 11.824 | 7.295 | 8.862 | 13.956 | 0.079 | 0.127 | 0.241 |
| 7 | A2,B,A,A,B,A2 | 0.032 | 2.57 | A2 | 30.462 | 30.434 | 31.158 | 28.704 | 2.649 | 2.530 | 5.700 | 7.229 | 10.883 | 7.019 | 9.018 | 13.626 | 0.081 | 0.127 | 0.244 |
| 7 | A2,B,A,A,B,A2 | 0.032 | 2.57 | B1 | 30.092 | 30.880 | 31.955 | 28.950 | 3.179 | 2.595 | 5.818 | 7.378 | 11.225 | 6.895 | 9.174 | 13.784 | 0.077 | 0.127 | 0.241 |
| 7 | A2,B,A,A,B,A2 | 0.032 | 2.57 | B2 | 31.294 | 31.113 | 31.586 | 29.439 | 2.978 | 2.681 | 5.925 | 7.183 | 11.418 | 7.238 | 9.042 | 13.816 | 0.076 | 0.125 | 0.243 |
| 7 | A2,B,A,A,B,A2 | 0.032 | 2.57 | A21 | 30.724 | 29.855 | 30.239 | 28.839 | 2.864 | 2.657 | 5.794 | 7.124 | 11.241 | 7.381 | 8.853 | 13.739 | 0.081 | 0.126 | 0.244 |
| 7 | A2,B,A,A,B,A2 | 0.032 | 2.57 | A22 | 30.716 | 31.869 | 31.575 | 28.228 | 2.960 | 2.579 | 5.938 | 7.029 | 11.367 | 7.260 | 9.008 | 14.010 | 0.080 | 0.125 | 0.244 |
| 8 | A,A2,B,B,A2,A | 0.039 | 2.57 | A1 | 31.462 | 32.365 | 31.798 | 29.336 | 3.095 | 2.390 | 5.900 | 7.255 | 11.137 | 7.215 | 8.924 | 14.055 | 0.078 | 0.125 | 0.243 |
| 8 | A,A2,B,B,A2,A | 0.039 | 2.57 | A2 | 31.242 | 31.261 | 31.803 | 29.243 | 2.895 | 2.728 | 6.094 | 7.118 | 11.139 | 7.408 | 9.205 | 13.652 | 0.081 | 0.129 | 0.245 |
| 8 | A,A2,B,B,A2,A | 0.039 | 2.57 | B1 | 31.225 | 32.145 | 31.193 | 29.249 | 2.913 | 2.626 | 5.937 | 7.416 | 11.086 | 7.314 | 9.163 | 13.405 | 0.080 | 0.127 | 0.242 |
| 8 | A,A2,B,B,A2,A | 0.039 | 2.57 | B2 | 30.030 | 30.572 | 30.800 | 29.529 | 2.926 | 2.647 | 5.929 | 7.182 | 11.156 | 7.310 | 9.044 | 13.730 | 0.080 | 0.126 | 0.244 |
| 8 | A,A2,B,B,A2,A | 0.039 | 2.57 | A21 | 31.042 | 31.790 | 31.803 | 29.401 | 3.183 | 2.602 | 5.859 | 6.996 | 11.438 | 7.161 | 8.998 | 13.628 | 0.080 | 0.126 | 0.241 |
| 8 | A,A2,B,B,A2,A | 0.039 | 2.57 | A22 | 31.244 | 31.172 | 31.895 | 28.789 | 3.002 | 2.443 | 5.995 | 7.303 | 11.338 | 7.383 | 9.012 | 13.629 | 0.080 | 0.133 | 0.250 |
| 9 | B,A2,A,A,A2,B | 0.032 | 2.30 | A1 | 31.587 | 31.712 | 31.637 | 29.045 | 2.936 | 2.481 | 5.960 | 7.227 | 11.076 | 7.325 | 9.178 | 13.956 | 0.077 | 0.126 | 0.242 |
| 9 | B,A2,A,A,A2,B | 0.032 | 2.30 | A2 | 31.479 | 32.074 | 31.530 | 29.080 | 3.030 | 2.716 | 5.806 | 7.182 | 11.038 | 7.260 | 8.966 | 13.660 | 0.078 | 0.125 | 0.242 |
| 9 | B,A2,A,A,A2,B | 0.032 | 2.30 | B1 | 30.828 | 31.865 | 32.339 | 29.113 | 3.217 | 2.631 | 5.943 | 7.221 | 11.208 | 7.368 | 8.962 | 13.842 | 0.077 | 0.125 | 0.241 |
| 9 | B,A2,A,A,A2,B | 0.032 | 2.30 | B2 | 31.195 | 31.272 | 31.702 | 29.093 | 2.882 | 2.582 | 5.873 | 7.090 | 11.110 | 7.159 | 8.895 | 13.803 | 0.075 | 0.124 | 0.240 |
| 9 | B,A2,A,A,A2,B | 0.032 | 2.30 | A21 | 31.368 | 31.254 | 31.172 | 28.537 | 2.777 | 2.573 | 5.716 | 7.079 | 11.052 | 6.965 | 9.141 | 13.676 | 0.077 | 0.128 | 0.241 |
| 9 | B,A2,A,A,A2,B | 0.032 | 2.30 | A22 | 31.073 | 31.078 | 31.391 | 28.806 | 2.822 | 2.592 | 5.968 | 7.508 | 10.963 | 7.409 | 9.055 | 13.683 | 0.076 | 0.127 | 0.243 |
| 10 | A,B,A2,A2,B,A | 0.035 | 2.68 | A1 | 29.886 | 30.980 | 30.784 | 28.400 | 2.977 | 2.584 | 5.852 | 7.007 | 11.336 | 7.223 | 8.959 | 13.782 | 0.079 | 0.127 | 0.244 |
| 10 | A,B,A2,A2,B,A | 0.035 | 2.68 | A2 | 31.463 | 31.456 | 30.342 | 29.540 | 2.632 | 2.627 | 5.869 | 7.079 | 10.963 | 7.007 | 8.930 | 13.783 | 0.078 | 0.125 | 0.242 |
| 10 | A,B,A2,A2,B,A | 0.035 | 2.68 | B1 | 31.229 | 32.048 | 31.275 | 29.473 | 2.904 | 2.654 | 6.063 | 7.421 | 11.055 | 7.435 | 9.415 | 13.636 | 0.080 | 0.127 | 0.242 |
| 10 | A,B,A2,A2,B,A | 0.035 | 2.68 | B2 | 31.281 | 32.456 | 32.034 | 29.055 | 3.245 | 2.487 | 5.903 | 7.156 | 11.214 | 7.158 | 8.985 | 13.579 | 0.077 | 0.126 | 0.243 |
| 10 | A,B,A2,A2,B,A | 0.035 | 2.68 | A21 | 31.014 | 31.901 | 31.161 | 27.377 | 2.940 | 2.347 | 5.947 | 6.994 | 11.082 | 7.035 | 8.924 | 13.643 | 0.077 | 0.127 | 0.247 |
| 10 | A,B,A2,A2,B,A | 0.035 | 2.68 | A22 | 31.468 | 31.471 | 31.533 | 28.971 | 2.948 | 2.557 | 6.008 | 7.098 | 11.041 | 7.319 | 9.010 | 13.273 | 0.078 | 0.128 | 0.246 |
| 11 | B,A,A2,A2,A,B | 0.036 | 2.90 | A1 | 30.568 | 30.585 | 30.656 | 28.919 | 2.987 | 2.764 | 5.951 | 7.042 | 11.124 | 7.277 | 8.926 | 13.588 | 0.077 | 0.126 | 0.242 |
| 11 | B,A,A2,A2,A,B | 0.036 | 2.90 | A2 | 31.954 | 31.776 | 32.069 | 30.466 | 3.077 | 2.661 | 5.928 | 7.389 | 11.032 | 7.120 | 8.896 | 13.682 | 0.077 | 0.127 | 0.247 |
| 11 | B,A,A2,A2,A,B | 0.036 | 2.90 | B1 | 31.624 | 31.676 | 31.295 | 28.958 | 2.941 | 2.748 | 5.865 | 7.139 | 11.134 | 7.362 | 8.987 | 13.690 | 0.078 | 0.126 | 0.243 |
| 11 | B,A,A2,A2,A,B | 0.036 | 2.90 | B2 | 31.613 | 31.132 | 31.712 | 29.037 | 3.189 | 2.604 | 6.006 | 7.072 | 10.939 | 7.479 | 9.259 | 13.446 | 0.079 | 0.125 | 0.242 |
| 11 | B,A,A2,A2,A,B | 0.036 | 2.90 | A21 | 31.928 | 31.727 | 32.009 | 29.278 | 3.121 | 2.641 | 5.904 | 7.400 | 11.176 | 6.890 | 9.041 | 13.809 | 0.080 | 0.126 | 0.244 |
| 11 | B,A,A2,A2,A,B | 0.036 | 2.90 | A22 | 30.706 | 30.893 | 30.545 | 29.238 | 2.720 | 2.597 | 5.905 | 7.099 | 10.886 | 7.384 | 9.040 | 13.590 | 0.078 | 0.127 | 0.243 |
| 12 | A2,A,B,B,A,A2 | 0.034 | 2.90 | A1 | 30.905 | 31.064 | 31.607 | 28.811 | 2.778 | 2.488 | 5.981 | 6.938 | 10.864 | 7.332 | 8.856 | 13.675 | 0.079 | 0.127 | 0.244 |
| 12 | A2,A,B,B,A,A2 | 0.034 | 2.90 | A2 | 31.887 | 32.404 | 31.921 | 28.759 | 3.116 | 2.687 | 5.831 | 7.197 | 11.443 | 7.218 | 8.932 | 13.734 | 0.083 | 0.128 | 0.245 |
| 12 | A2,A,B,B,A,A2 | 0.034 | 2.90 | B1 | 31.542 | 30.872 | 31.258 | 29.923 | 2.939 | 2.881 | 5.955 | 7.093 | 11.033 | 7.235 | 8.968 | 13.265 | 0.078 | 0.127 | 0.244 |
| 12 | A2,A,B,B,A,A2 | 0.034 | 2.90 | B2 | 30.022 | 30.764 | 31.148 | 28.921 | 2.892 | 2.537 | 5.981 | 7.500 | 11.075 | 7.271 | 9.070 | 13.647 | 0.076 | 0.124 | 0.242 |
| 12 | A2,A,B,B,A,A2 | 0.034 | 2.90 | A21 | 31.742 | 32.088 | 32.051 | 28.665 | 2.960 | 2.455 | 5.766 | 7.138 | 11.120 | 7.192 | 8.922 | 13.876 | 0.082 | 0.126 | 0.247 |
| 12 | A2,A,B,B,A,A2 | 0.034 | 2.90 | A22 | 30.681 | 31.036 | 30.811 | 28.645 | 2.718 | 2.546 | 5.823 | 7.121 | 11.085 | 7.166 | 8.793 | 13.889 | 0.080 | 0.127 | 0.244 |
| 13 | A2,B,A,A,B,A2 | 0.032 | 2.56 | A1 | 31.411 | 32.399 | 31.723 | 28.969 | 2.882 | 2.780 | 6.007 | 7.134 | 11.331 | 7.385 | 9.006 | 13.862 | 0.079 | 0.126 | 0.246 |
| 13 | A2,B,A,A,B,A2 | 0.032 | 2.56 | A2 | 31.590 | 31.687 | 31.435 | 29.273 | 2.962 | 2.636 | 5.886 | 7.169 | 11.309 | 7.339 | 8.977 | 13.684 | 0.079 | 0.129 | 0.245 |
| 13 | A2,B,A,A,B,A2 | 0.032 | 2.56 | B1 | 30.530 | 31.068 | 32.241 | 29.655 | 3.137 | 2.646 | 5.999 | 7.285 | 10.904 | 7.237 | 8.943 | 13.714 | 0.077 | 0.124 | 0.239 |
| 13 | A2,B,A,A,B,A2 | 0.032 | 2.56 | B2 | 30.363 | 31.583 | 31.459 | 29.839 | 2.951 | 2.608 | 5.874 | 7.063 | 11.021 | 7.014 | 8.925 | 13.577 | 0.078 | 0.126 | 0.240 |
| 13 | A2,B,A,A,B,A2 | 0.032 | 2.56 | A21 | 30.899 | 32.115 | 31.825 | 29.587 | 2.759 | 2.907 | 5.962 | 7.284 | 11.013 | 7.164 | 9.663 | 13.771 | 0.079 | 0.127 | 0.243 |
| 13 | A2,B,A,A,B,A2 | 0.032 | 2.56 | A22 | 30.955 | 31.446 | 30.711 | 28.282 | 2.747 | 2.434 | 6.226 | 7.031 | 11.275 | 7.472 | 8.884 | 13.709 | 0.082 | 0.128 | 0.242 |
| 14 | A,A2,B,B,A2,A | 0.044 | 2.71 | A1 | 31.796 | 31.489 | 31.024 | 27.919 | 2.899 | 2.299 | 5.848 | 7.326 | 11.188 | 7.074 | 9.011 | 14.026 | 0.079 | 0.128 | 0.242 |
| 14 | A,A2,B,B,A2,A | 0.044 | 2.71 | A2 | 31.660 | 31.896 | 31.740 | 29.708 | 3.175 | 2.868 | 5.967 | 7.048 | 11.120 | 7.216 | 8.830 | 13.639 | 0.079 | 0.128 | 0.247 |
| 14 | A,A2,B,B,A2,A | 0.044 | 2.71 | B1 | 30.735 | 31.577 | 31.602 | 29.123 | 3.104 | 2.710 | 5.970 | 7.026 | 11.226 | 7.019 | 9.010 | 13.534 | 0.079 | 0.124 | 0.240 |
| 14 | A,A2,B,B,A2,A | 0.044 | 2.71 | B2 | 31.466 | 30.839 | 31.017 | 28.895 | 2.648 | 2.588 | 6.129 | 7.257 | 11.208 | 7.511 | 9.047 | 13.773 | 0.080 | 0.125 | 0.241 |
| 14 | A,A2,B,B,A2,A | 0.044 | 2.71 | A21 | 30.621 | 31.860 | 31.965 | 29.768 | 2.990 | 2.668 | 5.967 | 6.935 | 11.276 | 7.442 | 8.934 | 13.622 | 0.078 | 0.125 | 0.243 |
| 14 | A,A2,B,B,A2,A | 0.044 | 2.71 | A22 | 31.920 | 30.900 | 31.381 | 29.907 | 2.839 | 2.788 | 5.634 | 7.111 | 11.206 | 6.932 | 9.000 | 13.666 | 0.079 | 0.128 | 0.246 |
| 15 | B,A2,A,A,A2,B | 0.029 | 2.93 | A1 | 31.451 | 31.430 | 31.822 | 29.417 | 3.114 | 2.735 | 5.968 | 7.174 | 10.875 | 7.263 | 9.117 | 13.572 | 0.082 | 0.128 | 0.244 |
| 15 | B,A2,A,A,A2,B | 0.029 | 2.93 | A2 | 31.707 | 31.302 | 31.277 | 29.456 | 3.074 | 2.800 | 5.745 | 7.311 | 11.093 | 7.212 | 9.030 | 13.450 | 0.076 | 0.125 | 0.242 |
| 15 | B,A2,A,A,A2,B | 0.029 | 2.93 | B1 | 30.740 | 31.407 | 31.058 | 29.164 | 2.951 | 2.672 | 5.949 | 7.020 | 11.310 | 7.297 | 9.037 | 14.191 | 0.080 | 0.125 | 0.247 |
| 15 | B,A2,A,A,A2,B | 0.029 | 2.93 | B2 | 31.388 | 31.983 | 31.237 | 29.267 | 2.723 | 2.502 | 5.679 | 7.187 | 10.953 | 7.047 | 9.031 | 13.424 | 0.079 | 0.127 | 0.240 |
| 15 | B,A2,A,A,A2,B | 0.029 | 2.93 | A21 | 31.020 | 30.979 | 30.913 | 28.674 | 3.005 | 2.669 | 5.883 | 7.091 | 11.155 | 7.255 | 8.979 | 13.607 | 0.080 | 0.129 | 0.244 |
| 15 | B,A2,A,A,A2,B | 0.029 | 2.93 | A22 | 31.086 | 31.275 | 31.878 | 28.625 | 3.014 | 2.578 | 5.992 | 7.041 | 11.089 | 7.410 | 8.903 | 13.399 | 0.080 | 0.127 | 0.244 |
| 16 | A,B,A2,A2,B,A | 0.040 | 2.93 | A1 | 30.342 | 31.537 | 30.930 | 29.457 | 2.889 | 2.707 | 5.826 | 7.242 | 11.125 | 7.244 | 9.031 | 13.831 | 0.079 | 0.126 | 0.242 |
| 16 | A,B,A2,A2,B,A | 0.040 | 2.93 | A2 | 31.507 | 31.905 | 31.872 | 29.717 | 2.990 | 2.717 | 5.767 | 7.254 | 11.331 | 7.285 | 9.362 | 13.751 | 0.076 | 0.127 | 0.243 |
| 16 | A,B,A2,A2,B,A | 0.040 | 2.93 | B1 | 31.538 | 33.135 | 31.812 | 29.877 | 2.849 | 2.649 | 5.839 | 7.039 | 11.134 | 7.130 | 8.998 | 13.814 | 0.078 | 0.126 | 0.243 |
| 16 | A,B,A2,A2,B,A | 0.040 | 2.93 | B2 | 31.227 | 31.553 | 32.158 | 30.330 | 3.091 | 2.876 | 5.920 | 7.068 | 11.134 | 7.337 | 9.008 | 13.674 | 0.077 | 0.126 | 0.242 |
| 16 | A,B,A2,A2,B,A | 0.040 | 2.93 | A21 | 30.737 | 31.055 | 31.331 | 28.506 | 3.005 | 2.474 | 5.950 | 7.342 | 11.337 | 7.156 | 9.330 | 13.887 | 0.083 | 0.130 | 0.249 |
| 16 | A,B,A2,A2,B,A | 0.040 | 2.93 | A22 | 30.347 | 30.616 | 30.315 | 30.088 | 2.832 | 2.733 | 6.029 | 7.205 | 11.376 | 7.165 | 9.112 | 13.774 | 0.082 | 0.124 | 0.243 |
| 17 | B,A,A2,A2,A,B | 0.036 | 3.45 | A1 | 31.137 | 31.428 | 31.550 | 29.414 | 2.977 | 2.617 | 6.077 | 7.289 | 11.061 | 7.327 | 9.033 | 13.768 | 0.081 | 0.128 | 0.242 |
| 17 | B,A,A2,A2,A,B | 0.036 | 3.45 | A2 | 31.658 | 31.295 | 31.376 | 29.723 | 2.782 | 2.593 | 6.061 | 7.018 | 10.987 | 7.351 | 8.781 | 13.787 | 0.085 | 0.125 | 0.244 |
| 17 | B,A,A2,A2,A,B | 0.036 | 3.45 | B1 | 31.915 | 31.990 | 31.258 | 28.465 | 2.754 | 2.538 | 5.772 | 7.075 | 10.930 | 6.994 | 9.204 | 13.667 | 0.075 | 0.133 | 0.251 |
| 17 | B,A,A2,A2,A,B | 0.036 | 3.45 | B2 | 31.874 | 31.542 | 31.654 | 29.748 | 3.259 | 2.803 | 5.904 | 7.278 | 11.025 | 7.495 | 9.037 | 13.511 | 0.080 | 0.126 | 0.240 |
| 17 | B,A,A2,A2,A,B | 0.036 | 3.45 | A21 | 32.089 | 31.391 | 32.781 | 29.896 | 3.219 | 2.650 | 5.754 | 6.987 | 10.850 | 7.235 | 8.823 | 13.339 | 0.077 | 0.127 | 0.243 |
| 17 | B,A,A2,A2,A,B | 0.036 | 3.45 | A22 | 31.309 | 31.924 | 32.409 | 29.735 | 3.186 | 2.727 | 5.827 | 7.188 | 11.290 | 7.365 | 9.088 | 13.885 | 0.079 | 0.128 | 0.243 |
| 18 | A2,A,B,B,A,A2 | 0.035 | 3.45 | A1 | 31.511 | 32.181 | 31.766 | 29.418 | 3.057 | 2.577 | 6.043 | 7.085 | 11.413 | 7.480 | 8.937 | 13.926 | 0.081 | 0.126 | 0.243 |
| 18 | A2,A,B,B,A,A2 | 0.035 | 3.45 | A2 | 31.453 | 31.683 | 32.050 | 29.775 | 3.043 | 2.799 | 6.002 | 7.238 | 11.197 | 7.378 | 9.043 | 14.066 | 0.082 | 0.125 | 0.244 |
| 18 | A2,A,B,B,A,A2 | 0.035 | 3.45 | B1 | 31.385 | 31.994 | 31.307 | 28.067 | 2.876 | 2.605 | 5.742 | 7.357 | 11.121 | 7.293 | 9.128 | 13.944 | 0.076 | 0.124 | 0.242 |
| 18 | A2,A,B,B,A,A2 | 0.035 | 3.45 | B2 | 30.996 | 32.018 | 30.736 | 29.036 | 2.831 | 2.640 | 5.895 | 7.008 | 11.352 | 7.306 | 9.023 | 13.572 | 0.080 | 0.130 | 0.254 |
| 18 | A2,A,B,B,A,A2 | 0.035 | 3.45 | A21 | 30.504 | 30.997 | 31.577 | 29.055 | 2.883 | 2.505 | 5.981 | 7.101 | 11.177 | 7.106 | 8.958 | 13.433 | 0.082 | 0.129 | 0.243 |
| 18 | A2,A,B,B,A,A2 | 0.035 | 3.45 | A22 | 30.341 | 31.602 | 31.782 | 29.064 | 3.080 | 2.795 | 6.189 | 6.901 | 11.183 | 7.639 | 8.937 | 13.658 | 0.081 | 0.127 | 0.242 |
| 19 | A2,B,A,A,B,A2 | 0.039 | 2.65 | A1 | 31.151 | 31.654 | 31.238 | 30.427 | 2.884 | 2.753 | 5.911 | 7.151 | 11.663 | 7.333 | 8.883 | 14.120 | 0.079 | 0.126 | 0.244 |
| 19 | A2,B,A,A,B,A2 | 0.039 | 2.65 | A2 | 30.899 | 31.349 | 31.639 | 29.037 | 2.998 | 2.593 | 5.875 | 6.958 | 11.209 | 7.215 | 8.942 | 13.895 | 0.081 | 0.127 | 0.248 |
| 19 | A2,B,A,A,B,A2 | 0.039 | 2.65 | B1 | 31.237 | 31.727 | 31.333 | 29.416 | 2.951 | 2.600 | 5.878 | 7.166 | 11.412 | 7.371 | 9.025 | 14.009 | 0.078 | 0.126 | 0.241 |
| 19 | A2,B,A,A,B,A2 | 0.039 | 2.65 | B2 | 31.952 | 31.826 | 32.311 | 29.046 | 2.982 | 2.685 | 5.909 | 7.126 | 11.302 | 7.311 | 8.930 | 13.950 | 0.077 | 0.126 | 0.245 |
| 19 | A2,B,A,A,B,A2 | 0.039 | 2.65 | A21 | 30.938 | 31.963 | 31.657 | 30.110 | 3.061 | 2.796 | 5.975 | 7.011 | 11.180 | 7.192 | 8.873 | 13.933 | 0.079 | 0.126 | 0.243 |
| 19 | A2,B,A,A,B,A2 | 0.039 | 2.65 | A22 | 31.135 | 31.726 | 31.718 | 30.226 | 3.056 | 2.776 | 5.869 | 7.197 | 11.129 | 7.019 | 8.947 | 13.787 | 0.078 | 0.124 | 0.245 |
| 20 | A,A2,B,B,A2,A | 0.022 | 2.65 | A1 | 31.410 | 31.592 | 31.506 | 29.616 | 2.994 | 2.607 | 5.905 | 7.061 | 10.861 | 7.145 | 8.909 | 13.740 | 0.078 | 0.128 | 0.243 |
| 20 | A,A2,B,B,A2,A | 0.022 | 2.65 | A2 | 31.788 | 31.908 | 31.460 | 29.031 | 2.882 | 2.631 | 5.992 | 7.195 | 10.932 | 7.358 | 9.106 | 13.544 | 0.079 | 0.128 | 0.241 |
| 20 | A,A2,B,B,A2,A | 0.022 | 2.65 | B1 | 31.447 | 31.841 | 32.075 | 29.466 | 3.141 | 2.751 | 5.985 | 7.195 | 11.299 | 7.459 | 8.978 | 13.874 | 0.081 | 0.126 | 0.242 |
| 20 | A,A2,B,B,A2,A | 0.022 | 2.65 | B2 | 31.652 | 31.750 | 31.058 | 29.029 | 3.102 | 2.639 | 5.830 | 7.184 | 10.876 | 6.877 | 9.062 | 13.753 | 0.076 | 0.125 | 0.243 |
| 20 | A,A2,B,B,A2,A | 0.022 | 2.65 | A21 | 30.303 | 31.110 | 30.538 | 28.968 | 2.644 | 2.622 | 5.806 | 7.118 | 11.029 | 7.160 | 8.971 | 13.600 | 0.081 | 0.127 | 0.243 |
| 20 | A,A2,B,B,A2,A | 0.022 | 2.65 | A22 | 31.001 | 31.519 | 31.327 | 29.158 | 3.054 | 2.714 | 5.941 | 7.113 | 11.092 | 7.430 | 9.114 | 13.717 | 0.081 | 0.128 | 0.244 |
| 21 | B,A2,A,A,A2,B | 0.036 | 2.32 | A1 | 31.024 | 31.764 | 31.901 | 29.511 | 3.043 | 2.688 | 6.034 | 6.995 | 10.994 | 7.435 | 8.947 | 13.686 | 0.081 | 0.126 | 0.242 |
| 21 | B,A2,A,A,A2,B | 0.036 | 2.32 | A2 | 31.837 | 32.413 | 30.932 | 28.594 | 2.723 | 2.629 | 5.914 | 7.168 | 11.056 | 7.246 | 8.860 | 13.552 | 0.077 | 0.126 | 0.242 |
| 21 | B,A2,A,A,A2,B | 0.036 | 2.32 | B1 | 30.458 | 30.921 | 31.292 | 29.894 | 2.888 | 2.756 | 5.682 | 7.066 | 11.034 | 7.048 | 8.864 | 13.657 | 0.076 | 0.125 | 0.244 |
| 21 | B,A2,A,A,A2,B | 0.036 | 2.32 | B2 | 31.214 | 31.415 | 31.171 | 29.118 | 2.719 | 2.574 | 5.889 | 7.251 | 10.999 | 7.364 | 8.959 | 13.674 | 0.078 | 0.124 | 0.243 |
| 21 | B,A2,A,A,A2,B | 0.036 | 2.32 | A21 | 31.728 | 31.582 | 30.883 | 30.030 | 2.885 | 3.027 | 5.985 | 7.284 | 11.347 | 7.380 | 9.212 | 13.599 | 0.081 | 0.130 | 0.246 |
| 21 | B,A2,A,A,A2,B | 0.036 | 2.32 | A22 | 30.547 | 31.283 | 30.733 | 28.228 | 2.751 | 2.643 | 5.921 | 7.117 | 11.076 | 7.265 | 8.925 | 13.615 | 0.081 | 0.127 | 0.246 |
| 22 | A,B,A2,A2,B,A | 0.033 | 2.88 | A1 | 31.026 | 30.716 | 30.957 | 29.301 | 2.845 | 2.809 | 5.821 | 7.189 | 10.908 | 7.280 | 9.049 | 13.515 | 0.080 | 0.128 | 0.241 |
| 22 | A,B,A2,A2,B,A | 0.033 | 2.88 | A2 | 30.865 | 31.744 | 32.449 | 29.179 | 3.251 | 2.674 | 5.915 | 7.297 | 11.006 | 7.277 | 9.129 | 13.814 | 0.077 | 0.127 | 0.242 |
| 22 | A,B,A2,A2,B,A | 0.033 | 2.88 | B1 | 30.642 | 31.147 | 31.595 | 28.191 | 3.000 | 2.561 | 5.967 | 7.150 | 11.014 | 7.213 | 9.061 | 13.636 | 0.079 | 0.126 | 0.243 |
| 22 | A,B,A2,A2,B,A | 0.033 | 2.88 | B2 | 31.050 | 30.942 | 31.636 | 29.352 | 3.015 | 2.672 | 6.147 | 7.030 | 11.595 | 7.355 | 8.929 | 13.780 | 0.081 | 0.126 | 0.242 |
| 22 | A,B,A2,A2,B,A | 0.033 | 2.88 | A21 | 31.377 | 32.181 | 31.301 | 27.757 | 2.975 | 2.528 | 6.013 | 7.104 | 11.202 | 7.442 | 8.990 | 13.955 | 0.081 | 0.128 | 0.243 |
| 22 | A,B,A2,A2,B,A | 0.033 | 2.88 | A22 | 30.893 | 31.509 | 31.480 | 29.636 | 2.882 | 2.647 | 5.833 | 7.236 | 11.063 | 7.182 | 8.949 | 13.856 | 0.078 | 0.126 | 0.243 |
| 23 | B,A,A2,A2,A,B | 0.037 | 3.03 | A1 | 31.136 | 31.847 | 31.268 | 29.510 | 2.862 | 2.759 | 5.949 | 6.967 | 11.191 | 7.200 | 8.955 | 13.865 | 0.082 | 0.126 | 0.242 |
| 23 | B,A,A2,A2,A,B | 0.037 | 3.03 | A2 | 31.589 | 31.483 | 31.768 | 30.755 | 2.935 | 2.944 | 6.029 | 7.366 | 11.927 | 7.530 | 9.295 | 14.439 | 0.080 | 0.125 | 0.242 |
| 23 | B,A,A2,A2,A,B | 0.037 | 3.03 | B1 | 31.655 | 30.943 | 31.855 | 29.216 | 3.239 | 2.734 | 5.927 | 7.151 | 11.164 | 7.241 | 9.135 | 13.870 | 0.076 | 0.126 | 0.241 |
| 23 | B,A,A2,A2,A,B | 0.037 | 3.03 | B2 | 30.334 | 31.649 | 31.637 | 28.504 | 2.969 | 2.588 | 6.026 | 7.141 | 10.867 | 7.599 | 8.904 | 13.501 | 0.077 | 0.125 | 0.243 |
| 23 | B,A,A2,A2,A,B | 0.037 | 3.03 | A21 | 30.896 | 31.408 | 31.284 | 28.096 | 2.769 | 2.578 | 5.900 | 7.211 | 10.855 | 7.392 | 8.907 | 13.572 | 0.078 | 0.126 | 0.245 |
| 23 | B,A,A2,A2,A,B | 0.037 | 3.03 | A22 | 30.346 | 30.433 | 31.236 | 28.945 | 3.003 | 2.499 | 5.995 | 7.150 | 10.930 | 7.370 | 9.030 | 13.750 | 0.080 | 0.128 | 0.245 |

## Số thô ABBA `Off` lượt 2 (`path-b9-off2b`, `parse.py --rows`)

### Số thô (ms) từng lần chạy

| vòng | thứ tự | tải_ngoài | loadavg | lần | render:Off | render:Counters | render:Timings | render:GpuTimings | encode:Timings | encode:GpuTimings | vp:render:M0 | vp:render:M4 | vp:render:M15 | vp:render95:M0 | vp:render95:M4 | vp:render95:M15 | vp:encode:M0 | vp:encode:M4 | vp:encode:M15 |
|---|---|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 | A2,A,B,B,A,A2 | 0.036 | 2.04 | A1 | 31.023 | 31.198 | 31.216 | 28.393 | 2.920 | 2.609 | 5.877 | 7.058 | 11.066 | 7.252 | 8.815 | 13.785 | 0.080 | 0.125 | 0.243 |
| 0 | A2,A,B,B,A,A2 | 0.036 | 2.04 | A2 | 30.015 | 31.157 | 30.672 | 28.353 | 2.789 | 2.593 | 6.302 | 7.278 | 11.130 | 7.546 | 9.121 | 13.841 | 0.076 | 0.127 | 0.244 |
| 0 | A2,A,B,B,A,A2 | 0.036 | 2.04 | B1 | 31.847 | 32.148 | 31.970 | 29.144 | 2.943 | 2.555 | 5.870 | 6.816 | 11.064 | 7.251 | 8.736 | 13.758 | 0.077 | 0.126 | 0.243 |
| 0 | A2,A,B,B,A,A2 | 0.036 | 2.04 | B2 | 30.568 | 31.196 | 30.623 | 28.906 | 2.873 | 2.434 | 6.036 | 7.066 | 10.920 | 7.792 | 9.020 | 13.662 | 0.083 | 0.125 | 0.242 |
| 0 | A2,A,B,B,A,A2 | 0.036 | 2.04 | A21 | 30.337 | 31.221 | 30.768 | 28.593 | 2.938 | 2.471 | 5.796 | 7.048 | 11.450 | 7.035 | 8.950 | 13.978 | 0.081 | 0.126 | 0.243 |
| 0 | A2,A,B,B,A,A2 | 0.036 | 2.04 | A22 | 31.397 | 31.543 | 31.690 | 29.852 | 2.994 | 2.955 | 5.772 | 7.207 | 11.181 | 7.096 | 9.177 | 13.679 | 0.080 | 0.130 | 0.243 |
| 1 | A2,B,A,A,B,A2 | 0.038 | 2.04 | A1 | 30.783 | 30.865 | 30.457 | 28.121 | 2.824 | 2.473 | 6.067 | 7.290 | 11.219 | 7.281 | 9.052 | 13.708 | 0.081 | 0.127 | 0.242 |
| 1 | A2,B,A,A,B,A2 | 0.038 | 2.04 | A2 | 31.951 | 30.817 | 31.870 | 28.860 | 3.150 | 2.583 | 5.979 | 7.180 | 11.092 | 7.031 | 9.104 | 13.679 | 0.081 | 0.127 | 0.245 |
| 1 | A2,B,A,A,B,A2 | 0.038 | 2.04 | B1 | 30.737 | 31.054 | 31.542 | 29.429 | 2.933 | 2.739 | 5.807 | 7.065 | 11.094 | 7.186 | 9.036 | 13.489 | 0.079 | 0.127 | 0.242 |
| 1 | A2,B,A,A,B,A2 | 0.038 | 2.04 | B2 | 30.694 | 30.102 | 30.796 | 28.330 | 2.908 | 2.306 | 5.737 | 7.041 | 11.087 | 7.384 | 8.832 | 13.868 | 0.078 | 0.125 | 0.241 |
| 1 | A2,B,A,A,B,A2 | 0.038 | 2.04 | A21 | 31.605 | 31.458 | 31.802 | 30.172 | 2.814 | 2.609 | 5.927 | 7.010 | 10.956 | 7.223 | 8.895 | 13.550 | 0.079 | 0.125 | 0.241 |
| 1 | A2,B,A,A,B,A2 | 0.038 | 2.04 | A22 | 32.607 | 31.660 | 31.735 | 29.292 | 2.861 | 2.661 | 5.921 | 7.149 | 10.989 | 7.142 | 9.128 | 13.735 | 0.079 | 0.127 | 0.244 |
| 2 | A,A2,B,B,A2,A | 0.030 | 2.65 | A1 | 30.736 | 31.442 | 31.392 | 29.445 | 2.954 | 2.597 | 6.111 | 7.113 | 11.764 | 7.435 | 9.067 | 14.082 | 0.081 | 0.127 | 0.242 |
| 2 | A,A2,B,B,A2,A | 0.030 | 2.65 | A2 | 31.354 | 31.446 | 32.645 | 28.591 | 3.213 | 2.749 | 6.040 | 7.342 | 11.262 | 7.307 | 9.099 | 13.825 | 0.079 | 0.127 | 0.241 |
| 2 | A,A2,B,B,A2,A | 0.030 | 2.65 | B1 | 31.124 | 31.504 | 31.820 | 28.933 | 3.068 | 2.601 | 5.471 | 7.302 | 11.405 | 6.822 | 9.046 | 13.567 | 0.077 | 0.124 | 0.240 |
| 2 | A,A2,B,B,A2,A | 0.030 | 2.65 | B2 | 30.484 | 30.677 | 30.854 | 28.264 | 2.951 | 2.564 | 5.980 | 7.040 | 10.979 | 7.414 | 8.892 | 13.936 | 0.076 | 0.126 | 0.242 |
| 2 | A,A2,B,B,A2,A | 0.030 | 2.65 | A21 | 30.590 | 31.144 | 31.706 | 28.458 | 3.031 | 2.525 | 5.924 | 6.759 | 11.070 | 7.291 | 8.916 | 14.100 | 0.081 | 0.126 | 0.244 |
| 2 | A,A2,B,B,A2,A | 0.030 | 2.65 | A22 | 31.073 | 31.652 | 31.954 | 29.993 | 3.218 | 2.890 | 5.936 | 7.033 | 11.221 | 7.421 | 8.867 | 13.776 | 0.081 | 0.126 | 0.245 |
| 3 | B,A2,A,A,A2,B | 0.027 | 2.86 | A1 | 29.994 | 30.756 | 30.400 | 28.616 | 2.901 | 2.449 | 5.845 | 7.103 | 11.220 | 7.182 | 8.933 | 13.687 | 0.079 | 0.126 | 0.239 |
| 3 | B,A2,A,A,A2,B | 0.027 | 2.86 | A2 | 30.363 | 30.630 | 30.833 | 29.636 | 2.825 | 2.605 | 5.849 | 7.279 | 11.192 | 6.847 | 9.089 | 13.721 | 0.080 | 0.126 | 0.245 |
| 3 | B,A2,A,A,A2,B | 0.027 | 2.86 | B1 | 31.718 | 31.235 | 31.295 | 29.679 | 2.860 | 2.552 | 6.029 | 7.219 | 11.043 | 7.306 | 9.031 | 13.660 | 0.078 | 0.125 | 0.241 |
| 3 | B,A2,A,A,A2,B | 0.027 | 2.86 | B2 | 31.490 | 31.436 | 31.688 | 29.135 | 2.862 | 2.625 | 5.992 | 6.931 | 11.032 | 7.487 | 8.896 | 13.627 | 0.080 | 0.125 | 0.240 |
| 3 | B,A2,A,A,A2,B | 0.027 | 2.86 | A21 | 31.052 | 31.721 | 31.605 | 28.620 | 2.963 | 2.491 | 5.918 | 6.952 | 10.823 | 7.222 | 8.953 | 13.639 | 0.078 | 0.125 | 0.245 |
| 3 | B,A2,A,A,A2,B | 0.027 | 2.86 | A22 | 31.590 | 31.489 | 30.972 | 30.955 | 2.842 | 2.893 | 5.858 | 7.118 | 11.254 | 7.292 | 8.942 | 13.656 | 0.077 | 0.126 | 0.242 |
| 4 | A,B,A2,A2,B,A | 0.034 | 2.86 | A1 | 30.937 | 31.422 | 30.702 | 29.408 | 2.982 | 2.765 | 5.864 | 7.076 | 11.270 | 7.168 | 9.061 | 13.542 | 0.078 | 0.127 | 0.243 |
| 4 | A,B,A2,A2,B,A | 0.034 | 2.86 | A2 | 31.109 | 31.533 | 31.291 | 28.382 | 3.184 | 2.596 | 6.057 | 7.488 | 11.323 | 7.257 | 9.358 | 13.898 | 0.079 | 0.133 | 0.243 |
| 4 | A,B,A2,A2,B,A | 0.034 | 2.86 | B1 | 30.607 | 30.911 | 30.257 | 28.149 | 2.567 | 2.564 | 5.659 | 7.242 | 11.156 | 6.928 | 9.244 | 13.377 | 0.087 | 0.141 | 0.254 |
| 4 | A,B,A2,A2,B,A | 0.034 | 2.86 | B2 | 31.761 | 31.306 | 31.539 | 29.413 | 2.895 | 2.548 | 5.942 | 7.130 | 11.126 | 7.253 | 9.090 | 13.821 | 0.077 | 0.126 | 0.240 |
| 4 | A,B,A2,A2,B,A | 0.034 | 2.86 | A21 | 29.914 | 31.217 | 30.684 | 27.629 | 2.792 | 2.324 | 5.984 | 7.187 | 10.862 | 7.268 | 8.985 | 13.567 | 0.079 | 0.129 | 0.242 |
| 4 | A,B,A2,A2,B,A | 0.034 | 2.86 | A22 | 31.168 | 31.489 | 31.529 | 29.091 | 3.263 | 2.243 | 5.921 | 7.327 | 11.005 | 7.178 | 9.234 | 13.676 | 0.081 | 0.127 | 0.245 |
| 5 | B,A,A2,A2,A,B | 0.036 | 2.66 | A1 | 30.640 | 30.728 | 31.001 | 29.431 | 2.839 | 2.207 | 5.929 | 7.375 | 11.175 | 7.351 | 9.157 | 13.887 | 0.080 | 0.130 | 0.244 |
| 5 | B,A,A2,A2,A,B | 0.036 | 2.66 | A2 | 30.730 | 31.158 | 30.269 | 28.176 | 2.778 | 2.613 | 6.056 | 7.007 | 11.013 | 7.437 | 8.871 | 13.767 | 0.082 | 0.125 | 0.239 |
| 5 | B,A,A2,A2,A,B | 0.036 | 2.66 | B1 | 31.542 | 31.628 | 31.307 | 29.199 | 2.781 | 2.609 | 5.924 | 7.150 | 11.123 | 7.328 | 8.859 | 13.537 | 0.077 | 0.127 | 0.241 |
| 5 | B,A,A2,A2,A,B | 0.036 | 2.66 | B2 | 30.663 | 30.430 | 30.908 | 28.384 | 2.741 | 2.582 | 5.869 | 7.069 | 11.121 | 7.038 | 8.832 | 13.710 | 0.078 | 0.125 | 0.242 |
| 5 | B,A,A2,A2,A,B | 0.036 | 2.66 | A21 | 31.560 | 31.590 | 32.240 | 29.677 | 3.028 | 2.577 | 5.785 | 7.196 | 11.023 | 6.887 | 8.891 | 13.676 | 0.081 | 0.127 | 0.246 |
| 5 | B,A,A2,A2,A,B | 0.036 | 2.66 | A22 | 31.789 | 31.835 | 32.154 | 29.396 | 3.211 | 2.682 | 5.905 | 7.236 | 11.051 | 7.296 | 9.136 | 13.672 | 0.077 | 0.127 | 0.241 |
| 6 | A2,A,B,B,A,A2 | 0.026 | 2.66 | A1 | 31.337 | 32.326 | 31.048 | 28.682 | 2.936 | 2.594 | 5.921 | 7.236 | 11.604 | 7.237 | 9.072 | 13.779 | 0.081 | 0.127 | 0.242 |
| 6 | A2,A,B,B,A,A2 | 0.026 | 2.66 | A2 | 31.479 | 31.991 | 32.028 | 30.499 | 3.001 | 2.755 | 6.006 | 7.463 | 11.171 | 7.319 | 9.198 | 13.872 | 0.078 | 0.129 | 0.242 |
| 6 | A2,A,B,B,A,A2 | 0.026 | 2.66 | B1 | 30.762 | 31.433 | 30.978 | 28.784 | 2.832 | 2.557 | 5.791 | 6.888 | 11.086 | 7.161 | 8.845 | 13.551 | 0.080 | 0.124 | 0.243 |
| 6 | A2,A,B,B,A,A2 | 0.026 | 2.66 | B2 | 31.075 | 30.596 | 30.062 | 29.247 | 2.578 | 2.587 | 5.968 | 7.202 | 11.300 | 7.410 | 8.965 | 13.789 | 0.076 | 0.125 | 0.243 |
| 6 | A2,A,B,B,A,A2 | 0.026 | 2.66 | A21 | 31.430 | 31.254 | 31.630 | 29.319 | 2.957 | 2.369 | 5.973 | 7.226 | 11.402 | 7.290 | 9.023 | 13.632 | 0.078 | 0.127 | 0.246 |
| 6 | A2,A,B,B,A,A2 | 0.026 | 2.66 | A22 | 30.397 | 31.341 | 31.138 | 27.879 | 3.062 | 2.607 | 5.946 | 7.213 | 10.938 | 7.285 | 9.065 | 13.861 | 0.078 | 0.128 | 0.244 |
| 7 | A2,B,A,A,B,A2 | 0.034 | 2.33 | A1 | 31.821 | 32.195 | 32.129 | 29.128 | 3.082 | 2.504 | 5.911 | 7.326 | 11.031 | 7.192 | 9.012 | 13.664 | 0.078 | 0.127 | 0.244 |
| 7 | A2,B,A,A,B,A2 | 0.034 | 2.33 | A2 | 30.740 | 31.630 | 30.860 | 29.168 | 2.769 | 2.604 | 6.079 | 7.084 | 11.060 | 7.429 | 8.917 | 13.585 | 0.086 | 0.128 | 0.245 |
| 7 | A2,B,A,A,B,A2 | 0.034 | 2.33 | B1 | 31.110 | 31.340 | 32.356 | 28.754 | 3.186 | 2.600 | 5.875 | 7.217 | 11.131 | 7.198 | 8.987 | 13.921 | 0.075 | 0.125 | 0.243 |
| 7 | A2,B,A,A,B,A2 | 0.034 | 2.33 | B2 | 31.444 | 31.170 | 31.614 | 28.539 | 2.958 | 2.649 | 5.948 | 7.147 | 10.964 | 7.255 | 9.123 | 13.461 | 0.077 | 0.125 | 0.242 |
| 7 | A2,B,A,A,B,A2 | 0.034 | 2.33 | A21 | 31.218 | 31.353 | 30.947 | 29.158 | 2.941 | 2.565 | 5.893 | 6.975 | 10.991 | 7.211 | 8.883 | 13.341 | 0.079 | 0.129 | 0.248 |
| 7 | A2,B,A,A,B,A2 | 0.034 | 2.33 | A22 | 30.641 | 31.108 | 32.591 | 28.988 | 3.083 | 2.651 | 5.881 | 7.100 | 11.487 | 7.176 | 8.848 | 13.906 | 0.078 | 0.125 | 0.245 |
| 8 | A,A2,B,B,A2,A | 0.037 | 2.55 | A1 | 30.947 | 31.225 | 31.083 | 28.127 | 2.962 | 2.488 | 5.900 | 7.023 | 11.314 | 7.475 | 9.285 | 14.011 | 0.078 | 0.127 | 0.242 |
| 8 | A,A2,B,B,A2,A | 0.037 | 2.55 | A2 | 31.037 | 30.610 | 31.373 | 29.088 | 2.800 | 2.583 | 6.002 | 7.226 | 11.103 | 7.294 | 9.216 | 13.847 | 0.077 | 0.127 | 0.242 |
| 8 | A,A2,B,B,A2,A | 0.037 | 2.55 | B1 | 30.115 | 30.657 | 30.251 | 29.225 | 2.707 | 2.561 | 6.024 | 7.130 | 11.248 | 7.262 | 9.144 | 13.698 | 0.076 | 0.128 | 0.241 |
| 8 | A,A2,B,B,A2,A | 0.037 | 2.55 | B2 | 31.192 | 30.771 | 31.319 | 28.439 | 2.963 | 2.554 | 5.933 | 7.211 | 10.963 | 7.254 | 8.954 | 13.620 | 0.078 | 0.126 | 0.243 |
| 8 | A,A2,B,B,A2,A | 0.037 | 2.55 | A21 | 31.409 | 31.807 | 31.979 | 28.362 | 3.013 | 2.497 | 5.907 | 7.079 | 11.218 | 7.220 | 9.137 | 13.846 | 0.078 | 0.127 | 0.244 |
| 8 | A,A2,B,B,A2,A | 0.037 | 2.55 | A22 | 30.497 | 30.709 | 32.105 | 28.558 | 3.266 | 2.674 | 5.832 | 7.390 | 10.976 | 7.376 | 9.025 | 13.701 | 0.079 | 0.127 | 0.245 |
| 9 | B,A2,A,A,A2,B | 0.037 | 2.55 | A1 | 30.907 | 31.369 | 31.355 | 28.274 | 2.970 | 2.617 | 5.929 | 7.206 | 11.150 | 7.398 | 9.087 | 13.697 | 0.083 | 0.130 | 0.247 |
| 9 | B,A2,A,A,A2,B | 0.037 | 2.55 | A2 | 30.586 | 30.769 | 31.305 | 29.340 | 2.949 | 2.667 | 5.919 | 6.933 | 10.982 | 7.216 | 8.991 | 13.757 | 0.077 | 0.127 | 0.246 |
| 9 | B,A2,A,A,A2,B | 0.037 | 2.55 | B1 | 31.843 | 30.568 | 31.093 | 28.732 | 2.745 | 2.413 | 6.057 | 7.278 | 10.981 | 7.362 | 9.085 | 13.854 | 0.078 | 0.125 | 0.245 |
| 9 | B,A2,A,A,A2,B | 0.037 | 2.55 | B2 | 30.589 | 31.425 | 31.584 | 28.468 | 3.018 | 2.526 | 5.937 | 7.244 | 10.925 | 7.170 | 8.949 | 13.780 | 0.079 | 0.125 | 0.241 |
| 9 | B,A2,A,A,A2,B | 0.037 | 2.55 | A21 | 31.747 | 31.680 | 31.292 | 29.650 | 2.798 | 2.749 | 5.874 | 7.112 | 11.053 | 6.914 | 8.926 | 13.645 | 0.076 | 0.126 | 0.244 |
| 9 | B,A2,A,A,A2,B | 0.037 | 2.55 | A22 | 29.761 | 29.845 | 30.481 | 29.506 | 2.958 | 2.896 | 6.006 | 6.981 | 11.149 | 7.514 | 8.839 | 13.708 | 0.082 | 0.128 | 0.243 |
| 10 | A,B,A2,A2,B,A | 0.034 | 2.34 | A1 | 31.088 | 31.526 | 30.938 | 28.588 | 2.728 | 2.757 | 5.981 | 7.146 | 10.880 | 7.307 | 8.985 | 13.521 | 0.077 | 0.126 | 0.244 |
| 10 | A,B,A2,A2,B,A | 0.034 | 2.34 | A2 | 30.374 | 30.405 | 30.897 | 28.872 | 2.994 | 2.796 | 5.910 | 7.001 | 11.133 | 7.198 | 8.785 | 13.902 | 0.081 | 0.127 | 0.244 |
| 10 | A,B,A2,A2,B,A | 0.034 | 2.34 | B1 | 30.023 | 30.563 | 30.982 | 27.905 | 3.152 | 2.600 | 5.886 | 7.011 | 10.957 | 7.301 | 8.912 | 13.847 | 0.082 | 0.126 | 0.243 |
| 10 | A,B,A2,A2,B,A | 0.034 | 2.34 | B2 | 31.419 | 31.029 | 31.257 | 28.377 | 2.835 | 2.548 | 6.021 | 7.049 | 10.918 | 7.386 | 8.942 | 13.905 | 0.076 | 0.124 | 0.242 |
| 10 | A,B,A2,A2,B,A | 0.034 | 2.34 | A21 | 30.555 | 31.688 | 32.195 | 29.490 | 3.247 | 2.743 | 5.982 | 6.922 | 11.240 | 7.235 | 8.890 | 13.966 | 0.079 | 0.127 | 0.246 |
| 10 | A,B,A2,A2,B,A | 0.034 | 2.34 | A22 | 31.918 | 32.448 | 32.041 | 28.710 | 3.197 | 2.582 | 5.851 | 7.157 | 10.926 | 7.504 | 8.989 | 13.592 | 0.082 | 0.129 | 0.242 |
| 11 | B,A,A2,A2,A,B | 0.034 | 2.07 | A1 | 30.945 | 31.438 | 31.853 | 30.376 | 3.033 | 2.817 | 6.017 | 7.124 | 10.987 | 7.286 | 9.038 | 13.558 | 0.077 | 0.126 | 0.244 |
| 11 | B,A,A2,A2,A,B | 0.034 | 2.07 | A2 | 30.734 | 32.128 | 31.563 | 28.908 | 3.031 | 2.642 | 5.960 | 7.325 | 10.955 | 7.099 | 9.033 | 13.837 | 0.085 | 0.125 | 0.243 |
| 11 | B,A,A2,A2,A,B | 0.034 | 2.07 | B1 | 29.549 | 30.796 | 31.058 | 28.730 | 3.135 | 2.556 | 5.828 | 7.011 | 11.117 | 6.913 | 9.032 | 13.767 | 0.079 | 0.127 | 0.246 |
| 11 | B,A,A2,A2,A,B | 0.034 | 2.07 | B2 | 31.489 | 31.553 | 31.170 | 28.921 | 2.972 | 2.551 | 6.025 | 7.203 | 10.979 | 7.283 | 8.974 | 13.919 | 0.078 | 0.124 | 0.242 |
| 11 | B,A,A2,A2,A,B | 0.034 | 2.07 | A21 | 30.777 | 30.979 | 30.695 | 28.823 | 3.040 | 2.431 | 5.934 | 7.098 | 11.186 | 7.335 | 8.983 | 13.634 | 0.080 | 0.130 | 0.243 |
| 11 | B,A,A2,A2,A,B | 0.034 | 2.07 | A22 | 30.343 | 30.654 | 31.186 | 29.708 | 2.774 | 2.839 | 5.816 | 7.340 | 11.092 | 7.226 | 9.106 | 13.971 | 0.077 | 0.128 | 0.246 |
| 12 | A2,A,B,B,A,A2 | 0.027 | 2.78 | A1 | 30.715 | 31.051 | 30.222 | 30.035 | 2.748 | 2.752 | 5.746 | 7.383 | 10.961 | 6.918 | 9.043 | 13.639 | 0.078 | 0.128 | 0.245 |
| 12 | A2,A,B,B,A,A2 | 0.027 | 2.78 | A2 | 30.671 | 31.642 | 29.824 | 28.335 | 2.747 | 2.615 | 6.451 | 7.146 | 11.056 | 7.497 | 9.011 | 13.591 | 0.080 | 0.127 | 0.240 |
| 12 | A2,A,B,B,A,A2 | 0.027 | 2.78 | B1 | 31.563 | 31.535 | 32.228 | 29.581 | 3.078 | 2.803 | 6.131 | 7.024 | 10.779 | 7.366 | 8.949 | 13.421 | 0.078 | 0.127 | 0.244 |
| 12 | A2,A,B,B,A,A2 | 0.027 | 2.78 | B2 | 31.245 | 31.929 | 32.074 | 28.503 | 2.966 | 2.640 | 5.819 | 7.247 | 11.141 | 7.313 | 9.102 | 13.558 | 0.079 | 0.125 | 0.242 |
| 12 | A2,A,B,B,A,A2 | 0.027 | 2.78 | A21 | 30.393 | 30.649 | 31.018 | 27.340 | 3.146 | 2.215 | 5.953 | 7.138 | 11.010 | 7.067 | 8.906 | 14.010 | 0.080 | 0.130 | 0.248 |
| 12 | A2,A,B,B,A,A2 | 0.027 | 2.78 | A22 | 31.372 | 31.871 | 31.414 | 28.892 | 3.054 | 2.682 | 5.613 | 7.092 | 11.164 | 6.846 | 8.962 | 13.445 | 0.079 | 0.126 | 0.244 |
| 13 | A2,B,A,A,B,A2 | 0.029 | 2.78 | A1 | 30.825 | 30.864 | 30.840 | 29.791 | 3.032 | 2.866 | 5.913 | 7.109 | 11.443 | 7.478 | 9.177 | 13.938 | 0.079 | 0.127 | 0.249 |
| 13 | A2,B,A,A,B,A2 | 0.029 | 2.78 | A2 | 31.228 | 31.534 | 30.946 | 29.204 | 3.151 | 2.530 | 6.008 | 7.457 | 10.960 | 7.307 | 9.195 | 13.468 | 0.079 | 0.127 | 0.241 |
| 13 | A2,B,A,A,B,A2 | 0.029 | 2.78 | B1 | 30.891 | 31.808 | 31.582 | 29.474 | 2.956 | 2.608 | 6.091 | 7.083 | 11.261 | 7.297 | 9.178 | 13.721 | 0.079 | 0.125 | 0.243 |
| 13 | A2,B,A,A,B,A2 | 0.029 | 2.78 | B2 | 30.443 | 31.313 | 31.219 | 29.005 | 2.987 | 2.606 | 5.790 | 7.240 | 11.076 | 7.181 | 9.109 | 13.668 | 0.079 | 0.126 | 0.243 |
| 13 | A2,B,A,A,B,A2 | 0.029 | 2.78 | A21 | 30.891 | 30.877 | 30.576 | 28.745 | 2.753 | 2.820 | 5.692 | 7.119 | 11.157 | 6.764 | 8.992 | 13.694 | 0.083 | 0.130 | 0.250 |
| 13 | A2,B,A,A,B,A2 | 0.029 | 2.78 | A22 | 29.981 | 30.468 | 30.751 | 28.610 | 2.944 | 2.596 | 6.046 | 7.209 | 11.041 | 7.395 | 9.115 | 13.550 | 0.080 | 0.127 | 0.245 |
| 14 | A,A2,B,B,A2,A | 0.028 | 2.58 | A1 | 30.772 | 32.084 | 31.198 | 29.808 | 2.889 | 2.726 | 5.900 | 7.329 | 11.235 | 7.026 | 9.082 | 13.504 | 0.078 | 0.129 | 0.247 |
| 14 | A,A2,B,B,A2,A | 0.028 | 2.58 | A2 | 29.945 | 30.483 | 30.317 | 29.211 | 3.061 | 2.255 | 6.110 | 7.091 | 11.183 | 7.565 | 9.020 | 13.537 | 0.080 | 0.126 | 0.242 |
| 14 | A,A2,B,B,A2,A | 0.028 | 2.58 | B1 | 30.850 | 31.981 | 31.484 | 29.268 | 2.875 | 2.568 | 5.668 | 7.095 | 11.080 | 7.161 | 8.937 | 13.717 | 0.079 | 0.124 | 0.242 |
| 14 | A,A2,B,B,A2,A | 0.028 | 2.58 | B2 | 30.836 | 30.879 | 31.206 | 30.350 | 2.758 | 2.687 | 6.351 | 7.243 | 11.024 | 7.615 | 8.932 | 13.772 | 0.080 | 0.124 | 0.241 |
| 14 | A,A2,B,B,A2,A | 0.028 | 2.58 | A21 | 31.306 | 30.853 | 31.604 | 29.192 | 2.977 | 2.621 | 5.984 | 7.242 | 10.960 | 7.289 | 9.189 | 13.542 | 0.078 | 0.125 | 0.241 |
| 14 | A,A2,B,B,A2,A | 0.028 | 2.58 | A22 | 31.229 | 30.958 | 31.348 | 29.522 | 3.245 | 2.675 | 5.888 | 7.139 | 11.126 | 7.152 | 8.898 | 13.543 | 0.077 | 0.127 | 0.247 |
| 15 | B,A2,A,A,A2,B | 0.039 | 2.58 | A1 | 33.120 | 33.761 | 33.568 | 30.722 | 3.031 | 2.603 | 6.010 | 7.001 | 11.295 | 7.400 | 8.823 | 14.027 | 0.081 | 0.127 | 0.245 |
| 15 | B,A2,A,A,A2,B | 0.039 | 2.58 | A2 | 31.623 | 31.812 | 31.879 | 29.059 | 3.173 | 2.444 | 6.181 | 7.140 | 11.245 | 7.302 | 9.039 | 13.863 | 0.081 | 0.128 | 0.246 |
| 15 | B,A2,A,A,A2,B | 0.039 | 2.58 | B1 | 34.876 | 35.610 | 35.444 | 32.710 | 3.298 | 3.065 | 5.924 | 7.143 | 11.107 | 7.155 | 8.958 | 13.593 | 0.078 | 0.134 | 0.252 |
| 15 | B,A2,A,A,A2,B | 0.039 | 2.58 | B2 | 30.927 | 31.273 | 30.591 | 28.781 | 2.888 | 2.556 | 5.882 | 7.395 | 10.754 | 7.339 | 9.200 | 13.564 | 0.076 | 0.128 | 0.242 |
| 15 | B,A2,A,A,A2,B | 0.039 | 2.58 | A21 | 31.254 | 32.022 | 32.334 | 29.540 | 3.096 | 2.646 | 5.925 | 7.171 | 11.352 | 7.318 | 9.033 | 13.677 | 0.079 | 0.127 | 0.244 |
| 15 | B,A2,A,A,A2,B | 0.039 | 2.58 | A22 | 29.780 | 30.640 | 30.582 | 27.963 | 2.859 | 2.623 | 5.959 | 7.156 | 11.219 | 7.259 | 8.922 | 13.724 | 0.080 | 0.127 | 0.244 |
| 16 | A,B,A2,A2,B,A | 0.035 | 2.35 | A1 | 30.689 | 31.303 | 32.423 | 29.070 | 3.093 | 2.590 | 5.921 | 7.139 | 11.245 | 7.003 | 9.066 | 13.514 | 0.076 | 0.127 | 0.244 |
| 16 | A,B,A2,A2,B,A | 0.035 | 2.35 | A2 | 30.457 | 30.966 | 30.315 | 28.263 | 2.905 | 2.594 | 5.878 | 7.075 | 11.460 | 7.106 | 8.944 | 14.026 | 0.079 | 0.126 | 0.247 |
| 16 | A,B,A2,A2,B,A | 0.035 | 2.35 | B1 | 31.040 | 31.133 | 32.134 | 29.399 | 2.868 | 2.822 | 5.525 | 7.040 | 11.033 | 7.057 | 8.899 | 13.732 | 0.078 | 0.126 | 0.244 |
| 16 | A,B,A2,A2,B,A | 0.035 | 2.35 | B2 | 30.841 | 30.633 | 29.986 | 28.551 | 2.610 | 2.616 | 5.788 | 6.971 | 10.987 | 7.229 | 8.824 | 13.673 | 0.080 | 0.124 | 0.240 |
| 16 | A,B,A2,A2,B,A | 0.035 | 2.35 | A21 | 30.668 | 31.484 | 31.455 | 29.526 | 3.120 | 2.841 | 5.833 | 7.364 | 11.013 | 6.904 | 9.245 | 13.959 | 0.079 | 0.128 | 0.244 |
| 16 | A,B,A2,A2,B,A | 0.035 | 2.35 | A22 | 30.835 | 31.582 | 31.920 | 29.517 | 3.053 | 2.729 | 5.839 | 7.270 | 10.893 | 7.202 | 9.174 | 13.658 | 0.079 | 0.126 | 0.242 |
| 17 | B,A,A2,A2,A,B | 0.024 | 2.30 | A1 | 30.915 | 31.055 | 30.705 | 28.005 | 2.753 | 2.590 | 5.931 | 7.096 | 11.073 | 7.206 | 8.921 | 13.582 | 0.077 | 0.124 | 0.241 |
| 17 | B,A,A2,A2,A,B | 0.024 | 2.30 | A2 | 30.475 | 31.853 | 30.922 | 28.478 | 2.832 | 2.596 | 5.739 | 7.226 | 11.206 | 6.899 | 8.983 | 13.675 | 0.079 | 0.131 | 0.250 |
| 17 | B,A,A2,A2,A,B | 0.024 | 2.30 | B1 | 31.338 | 31.623 | 31.544 | 29.862 | 2.926 | 2.721 | 6.112 | 6.885 | 10.838 | 7.299 | 8.922 | 13.415 | 0.079 | 0.125 | 0.238 |
| 17 | B,A,A2,A2,A,B | 0.024 | 2.30 | B2 | 29.733 | 30.074 | 30.428 | 28.301 | 2.759 | 2.569 | 5.887 | 7.084 | 11.101 | 7.084 | 8.957 | 13.746 | 0.078 | 0.126 | 0.239 |
| 17 | B,A,A2,A2,A,B | 0.024 | 2.30 | A21 | 30.462 | 30.267 | 30.346 | 27.961 | 2.997 | 2.561 | 5.965 | 7.132 | 11.051 | 7.348 | 9.145 | 13.851 | 0.078 | 0.126 | 0.243 |
| 17 | B,A,A2,A2,A,B | 0.024 | 2.30 | A22 | 30.563 | 31.420 | 31.311 | 28.860 | 3.098 | 2.818 | 5.945 | 7.047 | 11.323 | 7.424 | 8.900 | 13.750 | 0.079 | 0.125 | 0.241 |
| 18 | A2,A,B,B,A,A2 | 0.034 | 2.30 | A1 | 31.323 | 32.146 | 32.202 | 29.688 | 3.265 | 2.700 | 5.799 | 7.271 | 11.024 | 7.441 | 9.050 | 13.784 | 0.077 | 0.129 | 0.243 |
| 18 | A2,A,B,B,A,A2 | 0.034 | 2.30 | A2 | 30.907 | 31.932 | 31.821 | 29.106 | 3.200 | 2.718 | 5.894 | 7.085 | 11.251 | 7.124 | 8.943 | 13.847 | 0.081 | 0.126 | 0.242 |
| 18 | A2,A,B,B,A,A2 | 0.034 | 2.30 | B1 | 30.872 | 31.211 | 31.941 | 29.285 | 2.948 | 2.766 | 5.947 | 7.055 | 10.967 | 7.160 | 8.978 | 13.726 | 0.079 | 0.126 | 0.241 |
| 18 | A2,A,B,B,A,A2 | 0.034 | 2.30 | B2 | 30.023 | 30.453 | 30.278 | 28.783 | 2.678 | 2.654 | 5.840 | 7.051 | 11.019 | 7.208 | 9.077 | 13.451 | 0.080 | 0.128 | 0.241 |
| 18 | A2,A,B,B,A,A2 | 0.034 | 2.30 | A21 | 30.937 | 31.293 | 31.331 | 29.823 | 2.791 | 2.618 | 5.861 | 7.254 | 10.830 | 7.417 | 9.116 | 13.478 | 0.080 | 0.126 | 0.244 |
| 18 | A2,A,B,B,A,A2 | 0.034 | 2.30 | A22 | 31.127 | 31.137 | 32.234 | 30.422 | 3.210 | 2.863 | 5.982 | 7.137 | 11.150 | 7.222 | 9.023 | 13.935 | 0.082 | 0.128 | 0.242 |
| 19 | A2,B,A,A,B,A2 | 0.040 | 2.22 | A1 | 30.331 | 30.293 | 30.535 | 29.084 | 2.936 | 2.621 | 6.010 | 6.917 | 11.062 | 7.425 | 8.784 | 13.650 | 0.082 | 0.128 | 0.245 |
| 19 | A2,B,A,A,B,A2 | 0.040 | 2.22 | A2 | 31.071 | 30.965 | 31.311 | 28.917 | 3.065 | 2.599 | 5.964 | 7.341 | 11.034 | 7.040 | 9.092 | 13.602 | 0.078 | 0.127 | 0.241 |
| 19 | A2,B,A,A,B,A2 | 0.040 | 2.22 | B1 | 30.540 | 31.518 | 30.960 | 28.797 | 2.907 | 2.554 | 5.817 | 7.081 | 11.108 | 7.214 | 8.977 | 13.771 | 0.082 | 0.129 | 0.245 |
| 19 | A2,B,A,A,B,A2 | 0.040 | 2.22 | B2 | 30.929 | 31.590 | 31.327 | 28.986 | 2.924 | 2.711 | 5.762 | 7.104 | 10.926 | 7.191 | 9.046 | 13.643 | 0.077 | 0.128 | 0.240 |
| 19 | A2,B,A,A,B,A2 | 0.040 | 2.22 | A21 | 31.289 | 31.319 | 31.747 | 29.278 | 2.800 | 2.534 | 6.060 | 6.991 | 11.093 | 7.437 | 8.819 | 13.596 | 0.082 | 0.130 | 0.249 |
| 19 | A2,B,A,A,B,A2 | 0.040 | 2.22 | A22 | 30.169 | 31.338 | 30.790 | 27.972 | 2.935 | 2.469 | 5.809 | 7.137 | 10.952 | 7.174 | 8.985 | 13.660 | 0.077 | 0.125 | 0.242 |
| 20 | A,A2,B,B,A2,A | 0.036 | 2.30 | A1 | 31.173 | 32.015 | 31.820 | 29.040 | 2.988 | 2.609 | 6.297 | 7.204 | 11.555 | 7.592 | 9.119 | 13.907 | 0.081 | 0.127 | 0.242 |
| 20 | A,A2,B,B,A2,A | 0.036 | 2.30 | A2 | 31.413 | 31.543 | 32.057 | 28.388 | 3.028 | 2.221 | 5.988 | 7.114 | 11.023 | 7.467 | 8.994 | 13.763 | 0.078 | 0.128 | 0.245 |
| 20 | A,A2,B,B,A2,A | 0.036 | 2.30 | B1 | 30.229 | 30.759 | 30.701 | 28.240 | 2.925 | 2.528 | 5.839 | 6.865 | 10.923 | 7.168 | 8.926 | 13.525 | 0.080 | 0.126 | 0.241 |
| 20 | A,A2,B,B,A2,A | 0.036 | 2.30 | B2 | 30.808 | 31.589 | 30.981 | 29.274 | 2.630 | 2.509 | 5.890 | 6.907 | 11.014 | 7.355 | 8.908 | 13.694 | 0.081 | 0.126 | 0.242 |
| 20 | A,A2,B,B,A2,A | 0.036 | 2.30 | A21 | 31.203 | 31.925 | 31.867 | 29.334 | 3.233 | 2.845 | 5.804 | 7.041 | 10.899 | 7.218 | 8.960 | 13.454 | 0.081 | 0.125 | 0.246 |
| 20 | A,A2,B,B,A2,A | 0.036 | 2.30 | A22 | 30.962 | 31.436 | 31.639 | 30.125 | 3.156 | 2.804 | 6.034 | 7.011 | 11.103 | 7.378 | 8.895 | 13.728 | 0.079 | 0.127 | 0.243 |
| 21 | B,A2,A,A,A2,B | 0.036 | 2.30 | A1 | 30.849 | 30.436 | 31.794 | 28.194 | 3.047 | 2.675 | 5.844 | 7.174 | 11.115 | 7.268 | 9.031 | 13.744 | 0.078 | 0.127 | 0.244 |
| 21 | B,A2,A,A,A2,B | 0.036 | 2.30 | A2 | 30.298 | 31.281 | 31.325 | 29.261 | 2.967 | 2.585 | 5.826 | 7.161 | 10.990 | 7.101 | 9.327 | 13.868 | 0.078 | 0.128 | 0.241 |
| 21 | B,A2,A,A,A2,B | 0.036 | 2.30 | B1 | 30.914 | 31.637 | 31.334 | 29.472 | 3.105 | 2.438 | 5.801 | 7.063 | 10.974 | 7.152 | 8.982 | 13.678 | 0.078 | 0.125 | 0.240 |
| 21 | B,A2,A,A,A2,B | 0.036 | 2.30 | B2 | 31.585 | 30.987 | 32.120 | 30.929 | 3.002 | 2.795 | 5.824 | 7.276 | 10.842 | 7.154 | 9.097 | 13.693 | 0.076 | 0.125 | 0.242 |
| 21 | B,A2,A,A,A2,B | 0.036 | 2.30 | A21 | 31.132 | 31.715 | 31.271 | 29.058 | 2.969 | 2.675 | 5.790 | 6.882 | 11.260 | 6.835 | 8.655 | 13.561 | 0.080 | 0.126 | 0.242 |
| 21 | B,A2,A,A,A2,B | 0.036 | 2.30 | A22 | 30.740 | 30.669 | 31.033 | 29.750 | 2.692 | 2.703 | 5.604 | 7.089 | 11.126 | 7.194 | 8.947 | 13.646 | 0.080 | 0.126 | 0.242 |
| 22 | A,B,A2,A2,B,A | 0.035 | 2.83 | A1 | 31.094 | 30.952 | 31.776 | 28.462 | 2.934 | 2.171 | 5.807 | 7.251 | 10.982 | 7.079 | 9.067 | 13.604 | 0.083 | 0.129 | 0.243 |
| 22 | A,B,A2,A2,B,A | 0.035 | 2.83 | A2 | 31.059 | 31.202 | 30.228 | 29.283 | 2.954 | 2.599 | 5.968 | 7.091 | 11.047 | 7.631 | 9.176 | 13.976 | 0.079 | 0.126 | 0.244 |
| 22 | A,B,A2,A2,B,A | 0.035 | 2.83 | B1 | 30.037 | 31.183 | 30.400 | 28.691 | 2.808 | 2.619 | 5.882 | 7.052 | 11.311 | 7.022 | 9.179 | 13.849 | 0.090 | 0.138 | 0.256 |
| 22 | A,B,A2,A2,B,A | 0.035 | 2.83 | B2 | 31.226 | 31.188 | 31.836 | 28.293 | 3.191 | 2.591 | 5.845 | 7.110 | 11.018 | 7.174 | 8.886 | 13.536 | 0.079 | 0.130 | 0.245 |
| 22 | A,B,A2,A2,B,A | 0.035 | 2.83 | A21 | 31.091 | 31.797 | 31.637 | 29.465 | 2.944 | 2.483 | 6.080 | 7.130 | 11.095 | 7.314 | 8.917 | 14.128 | 0.081 | 0.127 | 0.248 |
| 22 | A,B,A2,A2,B,A | 0.035 | 2.83 | A22 | 31.622 | 31.117 | 31.375 | 29.072 | 2.738 | 2.484 | 5.943 | 6.894 | 10.951 | 7.210 | 8.885 | 13.577 | 0.077 | 0.127 | 0.245 |
| 23 | B,A,A2,A2,A,B | 0.028 | 2.83 | A1 | 31.564 | 31.221 | 32.087 | 28.358 | 3.206 | 2.444 | 5.901 | 6.933 | 11.050 | 6.887 | 9.021 | 13.639 | 0.078 | 0.126 | 0.243 |
| 23 | B,A,A2,A2,A,B | 0.028 | 2.83 | A2 | 30.574 | 31.612 | 31.504 | 29.199 | 2.975 | 2.600 | 5.918 | 7.207 | 11.014 | 7.296 | 9.181 | 13.541 | 0.084 | 0.130 | 0.248 |
| 23 | B,A,A2,A2,A,B | 0.028 | 2.83 | B1 | 30.907 | 31.025 | 31.537 | 28.207 | 2.923 | 2.719 | 5.835 | 7.623 | 11.228 | 7.169 | 9.341 | 14.176 | 0.078 | 0.130 | 0.246 |
| 23 | B,A,A2,A2,A,B | 0.028 | 2.83 | B2 | 31.507 | 30.553 | 32.463 | 30.176 | 3.169 | 2.721 | 5.867 | 7.025 | 11.252 | 7.143 | 9.092 | 14.150 | 0.076 | 0.128 | 0.240 |
| 23 | B,A,A2,A2,A,B | 0.028 | 2.83 | A21 | 30.100 | 30.106 | 30.449 | 28.605 | 2.772 | 2.620 | 5.863 | 7.275 | 11.068 | 7.101 | 9.024 | 13.731 | 0.080 | 0.126 | 0.247 |
| 23 | B,A,A2,A2,A,B | 0.028 | 2.83 | A22 | 30.456 | 30.044 | 30.567 | 28.239 | 2.864 | 2.581 | 5.929 | 7.102 | 10.927 | 7.402 | 8.979 | 13.684 | 0.079 | 0.129 | 0.242 |

## Số thô lượt `Auto` (`path-b9-auto1`, `parse.py --rows`)

### Số thô (ms) từng lần chạy

| vòng | thứ tự | tải_ngoài | loadavg | lần | render:Off | render:Counters | render:Timings | render:GpuTimings | encode:Timings | encode:GpuTimings | vp:render:M0 | vp:render:M4 | vp:render:M15 | vp:render95:M0 | vp:render95:M4 | vp:render95:M15 | vp:encode:M0 | vp:encode:M4 | vp:encode:M15 |
|---|---|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 | A2,A,B,B,A,A2 | 0.034 | 3.05 | A1 | 30.831 | 32.160 | 32.090 | 28.793 | 3.031 | 2.524 | 5.929 | 7.153 | 11.308 | 7.263 | 9.064 | 13.791 | 0.077 | 0.126 | 0.241 |
| 0 | A2,A,B,B,A,A2 | 0.034 | 3.05 | A2 | 30.936 | 31.097 | 31.535 | 28.699 | 2.975 | 2.427 | 5.739 | 7.074 | 10.814 | 7.234 | 8.904 | 13.404 | 0.081 | 0.126 | 0.244 |
| 0 | A2,A,B,B,A,A2 | 0.034 | 3.05 | B1 | 31.169 | 31.939 | 30.787 | 28.773 | 2.714 | 2.640 | 5.941 | 6.886 | 11.196 | 7.084 | 8.820 | 13.853 | 0.077 | 0.125 | 0.240 |
| 0 | A2,A,B,B,A,A2 | 0.034 | 3.05 | B2 | 31.610 | 32.450 | 31.601 | 29.770 | 2.903 | 2.556 | 6.021 | 7.283 | 11.057 | 7.592 | 8.996 | 13.921 | 0.085 | 0.126 | 0.241 |
| 0 | A2,A,B,B,A,A2 | 0.034 | 3.05 | A21 | 32.041 | 32.430 | 31.501 | 28.814 | 2.817 | 2.633 | 5.728 | 7.066 | 11.057 | 6.884 | 8.953 | 13.554 | 0.079 | 0.127 | 0.242 |
| 0 | A2,A,B,B,A,A2 | 0.034 | 3.05 | A22 | 31.483 | 31.430 | 32.030 | 30.555 | 3.040 | 2.849 | 5.947 | 7.227 | 11.169 | 7.343 | 8.957 | 13.696 | 0.079 | 0.127 | 0.242 |
| 1 | A2,B,A,A,B,A2 | 0.033 | 3.05 | A1 | 31.193 | 31.365 | 31.591 | 29.501 | 2.840 | 2.767 | 5.927 | 6.836 | 11.046 | 7.257 | 8.908 | 13.616 | 0.079 | 0.126 | 0.243 |
| 1 | A2,B,A,A,B,A2 | 0.033 | 3.05 | A2 | 30.339 | 30.500 | 30.483 | 28.953 | 2.807 | 2.643 | 5.832 | 7.010 | 11.111 | 7.330 | 8.903 | 13.761 | 0.080 | 0.128 | 0.248 |
| 1 | A2,B,A,A,B,A2 | 0.033 | 3.05 | B1 | 31.014 | 31.665 | 32.552 | 29.427 | 3.152 | 2.732 | 5.922 | 7.167 | 11.264 | 7.194 | 8.710 | 13.921 | 0.077 | 0.126 | 0.242 |
| 1 | A2,B,A,A,B,A2 | 0.033 | 3.05 | B2 | 31.440 | 31.146 | 32.427 | 28.718 | 3.260 | 2.690 | 5.836 | 7.009 | 11.019 | 7.292 | 8.874 | 13.654 | 0.078 | 0.125 | 0.239 |
| 1 | A2,B,A,A,B,A2 | 0.033 | 3.05 | A21 | 30.130 | 30.309 | 30.853 | 28.818 | 2.844 | 2.412 | 5.758 | 6.994 | 11.466 | 6.859 | 8.794 | 13.985 | 0.077 | 0.126 | 0.242 |
| 1 | A2,B,A,A,B,A2 | 0.033 | 3.05 | A22 | 31.052 | 31.452 | 32.214 | 31.023 | 3.168 | 2.736 | 5.878 | 7.129 | 11.064 | 7.266 | 9.037 | 13.972 | 0.077 | 0.126 | 0.243 |
| 2 | A,A2,B,B,A2,A | 0.039 | 2.44 | A1 | 30.590 | 32.294 | 30.977 | 29.386 | 2.807 | 2.752 | 5.921 | 7.099 | 11.482 | 7.292 | 8.941 | 13.973 | 0.080 | 0.127 | 0.248 |
| 2 | A,A2,B,B,A2,A | 0.039 | 2.44 | A2 | 31.174 | 31.347 | 32.503 | 29.502 | 3.329 | 2.600 | 6.062 | 7.062 | 11.183 | 7.277 | 9.040 | 13.587 | 0.080 | 0.125 | 0.242 |
| 2 | A,A2,B,B,A2,A | 0.039 | 2.44 | B1 | 30.846 | 30.118 | 30.446 | 28.785 | 2.876 | 2.650 | 5.704 | 6.990 | 11.719 | 6.943 | 8.955 | 13.791 | 0.076 | 0.124 | 0.243 |
| 2 | A,A2,B,B,A2,A | 0.039 | 2.44 | B2 | 31.342 | 31.961 | 31.736 | 29.038 | 2.908 | 2.722 | 5.891 | 6.900 | 10.924 | 7.250 | 8.868 | 13.725 | 0.079 | 0.125 | 0.242 |
| 2 | A,A2,B,B,A2,A | 0.039 | 2.44 | A21 | 31.842 | 31.463 | 31.921 | 29.085 | 3.245 | 2.594 | 5.902 | 7.134 | 11.377 | 7.348 | 8.944 | 13.966 | 0.080 | 0.126 | 0.249 |
| 2 | A,A2,B,B,A2,A | 0.039 | 2.44 | A22 | 31.318 | 32.034 | 31.845 | 29.232 | 2.977 | 2.754 | 5.923 | 7.215 | 10.851 | 7.124 | 8.928 | 13.599 | 0.079 | 0.126 | 0.243 |
| 3 | B,A2,A,A,A2,B | 0.033 | 2.44 | A1 | 31.213 | 31.740 | 31.877 | 29.646 | 3.188 | 2.768 | 5.881 | 7.010 | 11.009 | 7.131 | 8.845 | 13.636 | 0.081 | 0.125 | 0.242 |
| 3 | B,A2,A,A,A2,B | 0.033 | 2.44 | A2 | 31.301 | 30.119 | 31.687 | 28.836 | 3.036 | 2.577 | 5.915 | 7.111 | 11.019 | 7.252 | 9.060 | 13.616 | 0.080 | 0.130 | 0.244 |
| 3 | B,A2,A,A,A2,B | 0.033 | 2.44 | B1 | 31.827 | 32.473 | 31.992 | 29.483 | 3.027 | 2.677 | 6.000 | 7.144 | 11.076 | 7.371 | 9.048 | 13.517 | 0.081 | 0.128 | 0.243 |
| 3 | B,A2,A,A,A2,B | 0.033 | 2.44 | B2 | 31.206 | 31.619 | 31.494 | 29.568 | 2.919 | 2.709 | 5.847 | 7.092 | 10.983 | 7.294 | 8.944 | 13.427 | 0.080 | 0.124 | 0.241 |
| 3 | B,A2,A,A,A2,B | 0.033 | 2.44 | A21 | 30.702 | 31.243 | 31.234 | 28.002 | 2.825 | 2.609 | 5.851 | 7.153 | 11.109 | 7.326 | 9.024 | 13.663 | 0.089 | 0.139 | 0.253 |
| 3 | B,A2,A,A,A2,B | 0.033 | 2.44 | A22 | 29.932 | 30.746 | 30.938 | 28.488 | 2.818 | 2.598 | 5.929 | 7.284 | 10.881 | 7.226 | 9.048 | 13.574 | 0.079 | 0.128 | 0.242 |
| 4 | A,B,A2,A2,B,A | 0.031 | 1.95 | A1 | 31.087 | 32.209 | 31.619 | 30.175 | 3.003 | 2.781 | 5.755 | 7.194 | 11.127 | 7.047 | 9.082 | 13.537 | 0.080 | 0.127 | 0.243 |
| 4 | A,B,A2,A2,B,A | 0.031 | 1.95 | A2 | 30.742 | 31.264 | 30.887 | 29.193 | 2.879 | 2.676 | 6.023 | 7.270 | 11.476 | 7.373 | 9.364 | 13.861 | 0.081 | 0.128 | 0.243 |
| 4 | A,B,A2,A2,B,A | 0.031 | 1.95 | B1 | 31.302 | 31.635 | 32.553 | 29.614 | 3.221 | 2.632 | 5.847 | 7.080 | 11.359 | 6.839 | 9.034 | 13.620 | 0.077 | 0.125 | 0.240 |
| 4 | A,B,A2,A2,B,A | 0.031 | 1.95 | B2 | 30.649 | 30.922 | 31.342 | 28.354 | 2.950 | 2.409 | 5.947 | 7.091 | 11.059 | 7.328 | 8.918 | 13.565 | 0.077 | 0.127 | 0.241 |
| 4 | A,B,A2,A2,B,A | 0.031 | 1.95 | A21 | 32.006 | 31.273 | 32.215 | 28.802 | 3.173 | 2.740 | 5.981 | 6.969 | 11.061 | 7.270 | 9.038 | 13.751 | 0.080 | 0.129 | 0.246 |
| 4 | A,B,A2,A2,B,A | 0.031 | 1.95 | A22 | 31.809 | 31.978 | 32.173 | 28.928 | 3.002 | 2.616 | 5.912 | 7.059 | 10.921 | 7.161 | 9.036 | 13.328 | 0.079 | 0.128 | 0.244 |
| 5 | B,A,A2,A2,A,B | 0.031 | 2.29 | A1 | 31.250 | 31.651 | 32.274 | 29.346 | 3.044 | 2.821 | 6.019 | 6.951 | 10.914 | 7.485 | 8.906 | 13.725 | 0.082 | 0.126 | 0.243 |
| 5 | B,A,A2,A2,A,B | 0.031 | 2.29 | A2 | 30.478 | 31.649 | 30.584 | 28.313 | 3.039 | 2.571 | 5.895 | 7.010 | 10.944 | 7.228 | 8.978 | 13.487 | 0.076 | 0.125 | 0.242 |
| 5 | B,A,A2,A2,A,B | 0.031 | 2.29 | B1 | 31.786 | 32.624 | 32.109 | 29.934 | 2.955 | 2.466 | 5.921 | 7.113 | 10.928 | 7.239 | 8.891 | 13.757 | 0.078 | 0.126 | 0.241 |
| 5 | B,A,A2,A2,A,B | 0.031 | 2.29 | B2 | 31.245 | 31.884 | 31.865 | 29.075 | 3.073 | 2.589 | 6.142 | 7.282 | 11.057 | 7.512 | 9.057 | 13.791 | 0.081 | 0.127 | 0.240 |
| 5 | B,A,A2,A2,A,B | 0.031 | 2.29 | A21 | 31.180 | 31.517 | 32.203 | 29.094 | 3.101 | 2.321 | 5.839 | 7.170 | 11.089 | 7.113 | 9.019 | 13.537 | 0.078 | 0.130 | 0.245 |
| 5 | B,A,A2,A2,A,B | 0.031 | 2.29 | A22 | 31.009 | 32.122 | 31.443 | 29.208 | 2.902 | 2.618 | 5.897 | 7.118 | 10.887 | 7.286 | 8.920 | 13.446 | 0.081 | 0.128 | 0.243 |
| 6 | A2,A,B,B,A,A2 | 0.038 | 2.65 | A1 | 30.148 | 30.628 | 31.017 | 28.081 | 3.053 | 2.480 | 5.863 | 7.256 | 10.927 | 7.176 | 8.910 | 13.592 | 0.081 | 0.126 | 0.241 |
| 6 | A2,A,B,B,A,A2 | 0.038 | 2.65 | A2 | 31.272 | 31.108 | 30.711 | 29.332 | 2.833 | 2.824 | 5.920 | 7.260 | 11.208 | 7.362 | 8.820 | 13.494 | 0.081 | 0.127 | 0.241 |
| 6 | A2,A,B,B,A,A2 | 0.038 | 2.65 | B1 | 31.015 | 31.218 | 31.342 | 30.249 | 2.925 | 2.736 | 5.900 | 6.925 | 11.118 | 7.241 | 8.921 | 13.687 | 0.077 | 0.126 | 0.240 |
| 6 | A2,A,B,B,A,A2 | 0.038 | 2.65 | B2 | 29.705 | 32.012 | 32.028 | 29.890 | 2.866 | 2.800 | 6.024 | 7.085 | 10.884 | 7.291 | 8.996 | 13.436 | 0.079 | 0.126 | 0.241 |
| 6 | A2,A,B,B,A,A2 | 0.038 | 2.65 | A21 | 31.165 | 31.608 | 31.743 | 29.271 | 3.039 | 2.642 | 5.962 | 6.910 | 11.029 | 7.297 | 8.896 | 13.420 | 0.079 | 0.126 | 0.244 |
| 6 | A2,A,B,B,A,A2 | 0.038 | 2.65 | A22 | 30.582 | 31.312 | 31.724 | 29.206 | 2.975 | 2.580 | 5.949 | 7.008 | 11.015 | 7.352 | 8.885 | 13.760 | 0.080 | 0.125 | 0.242 |
| 7 | A2,B,A,A,B,A2 | 0.029 | 2.81 | A1 | 30.741 | 31.620 | 32.170 | 29.751 | 3.196 | 2.680 | 5.834 | 7.158 | 11.119 | 7.304 | 8.952 | 13.556 | 0.080 | 0.127 | 0.244 |
| 7 | A2,B,A,A,B,A2 | 0.029 | 2.81 | A2 | 30.280 | 32.018 | 31.110 | 29.938 | 2.594 | 2.769 | 5.522 | 7.104 | 11.367 | 7.238 | 8.888 | 14.018 | 0.078 | 0.126 | 0.247 |
| 7 | A2,B,A,A,B,A2 | 0.029 | 2.81 | B1 | 29.918 | 32.072 | 31.985 | 29.511 | 2.934 | 2.571 | 5.940 | 7.119 | 11.313 | 7.226 | 8.941 | 13.940 | 0.078 | 0.126 | 0.241 |
| 7 | A2,B,A,A,B,A2 | 0.029 | 2.81 | B2 | 31.811 | 31.685 | 32.183 | 28.248 | 3.122 | 2.633 | 5.719 | 7.048 | 11.328 | 7.382 | 8.938 | 13.914 | 0.078 | 0.124 | 0.240 |
| 7 | A2,B,A,A,B,A2 | 0.029 | 2.81 | A21 | 30.881 | 31.903 | 31.325 | 29.145 | 2.984 | 2.765 | 5.939 | 7.145 | 11.174 | 7.463 | 9.013 | 13.752 | 0.080 | 0.125 | 0.243 |
| 7 | A2,B,A,A,B,A2 | 0.029 | 2.81 | A22 | 31.344 | 30.863 | 31.727 | 28.847 | 2.833 | 2.396 | 5.909 | 7.019 | 10.944 | 7.376 | 8.924 | 13.420 | 0.082 | 0.127 | 0.243 |
| 8 | A,A2,B,B,A2,A | 0.034 | 2.81 | A1 | 30.951 | 30.842 | 31.432 | 30.248 | 3.054 | 2.685 | 5.899 | 7.009 | 11.234 | 7.239 | 8.995 | 13.926 | 0.079 | 0.128 | 0.244 |
| 8 | A,A2,B,B,A2,A | 0.034 | 2.81 | A2 | 30.793 | 32.221 | 31.714 | 30.153 | 3.145 | 2.906 | 5.961 | 7.099 | 11.177 | 7.216 | 8.936 | 13.589 | 0.079 | 0.128 | 0.243 |
| 8 | A,A2,B,B,A2,A | 0.034 | 2.81 | B1 | 30.925 | 31.057 | 31.110 | 29.349 | 2.741 | 2.607 | 5.954 | 7.130 | 11.264 | 7.155 | 8.942 | 13.760 | 0.078 | 0.123 | 0.239 |
| 8 | A,A2,B,B,A2,A | 0.034 | 2.81 | B2 | 32.083 | 31.713 | 32.029 | 28.165 | 3.173 | 2.408 | 5.881 | 7.046 | 10.880 | 7.223 | 9.026 | 13.674 | 0.078 | 0.127 | 0.240 |
| 8 | A,A2,B,B,A2,A | 0.034 | 2.81 | A21 | 30.181 | 31.068 | 31.367 | 28.799 | 3.152 | 2.492 | 5.795 | 7.312 | 11.330 | 6.885 | 9.276 | 13.807 | 0.079 | 0.126 | 0.239 |
| 8 | A,A2,B,B,A2,A | 0.034 | 2.81 | A22 | 30.884 | 31.521 | 31.765 | 30.098 | 3.197 | 2.647 | 5.994 | 7.229 | 11.397 | 7.364 | 8.906 | 13.668 | 0.078 | 0.126 | 0.243 |
| 9 | B,A2,A,A,A2,B | 0.032 | 2.56 | A1 | 30.783 | 30.920 | 31.466 | 29.232 | 2.941 | 2.742 | 6.087 | 7.433 | 11.220 | 7.428 | 9.329 | 14.067 | 0.078 | 0.125 | 0.244 |
| 9 | B,A2,A,A,A2,B | 0.032 | 2.56 | A2 | 29.728 | 31.066 | 31.276 | 28.983 | 3.418 | 2.728 | 6.054 | 7.116 | 10.927 | 7.313 | 8.985 | 13.660 | 0.080 | 0.127 | 0.245 |
| 9 | B,A2,A,A,A2,B | 0.032 | 2.56 | B1 | 31.018 | 31.508 | 31.715 | 29.582 | 3.074 | 2.698 | 5.836 | 7.054 | 11.334 | 7.289 | 8.860 | 13.705 | 0.076 | 0.124 | 0.239 |
| 9 | B,A2,A,A,A2,B | 0.032 | 2.56 | B2 | 30.973 | 31.465 | 31.673 | 29.753 | 2.867 | 2.735 | 5.935 | 7.271 | 11.187 | 7.199 | 9.049 | 13.607 | 0.077 | 0.126 | 0.242 |
| 9 | B,A2,A,A,A2,B | 0.032 | 2.56 | A21 | 30.925 | 31.053 | 31.908 | 29.330 | 3.019 | 2.563 | 5.891 | 6.908 | 11.203 | 7.228 | 8.749 | 13.716 | 0.079 | 0.130 | 0.243 |
| 9 | B,A2,A,A,A2,B | 0.032 | 2.56 | A22 | 30.925 | 32.235 | 31.798 | 29.444 | 2.985 | 2.615 | 5.951 | 7.080 | 11.158 | 7.440 | 9.009 | 13.744 | 0.081 | 0.126 | 0.243 |
| 10 | A,B,A2,A2,B,A | 0.027 | 2.64 | A1 | 31.781 | 31.286 | 32.807 | 29.751 | 3.322 | 2.661 | 5.912 | 7.105 | 11.001 | 7.350 | 9.028 | 13.468 | 0.082 | 0.127 | 0.246 |
| 10 | A,B,A2,A2,B,A | 0.027 | 2.64 | A2 | 29.448 | 31.692 | 31.454 | 29.264 | 2.985 | 2.626 | 6.133 | 6.985 | 10.996 | 7.472 | 8.935 | 13.871 | 0.081 | 0.126 | 0.247 |
| 10 | A,B,A2,A2,B,A | 0.027 | 2.64 | B1 | 31.052 | 32.153 | 31.048 | 29.422 | 2.896 | 2.888 | 5.810 | 7.260 | 10.852 | 7.214 | 9.108 | 13.784 | 0.078 | 0.126 | 0.239 |
| 10 | A,B,A2,A2,B,A | 0.027 | 2.64 | B2 | 30.699 | 31.308 | 31.813 | 29.428 | 3.014 | 2.958 | 5.834 | 7.208 | 10.908 | 7.371 | 8.957 | 13.630 | 0.078 | 0.125 | 0.242 |
| 10 | A,B,A2,A2,B,A | 0.027 | 2.64 | A21 | 31.511 | 31.504 | 30.898 | 29.355 | 2.823 | 2.762 | 5.863 | 7.085 | 11.514 | 7.296 | 8.909 | 13.774 | 0.079 | 0.126 | 0.245 |
| 10 | A,B,A2,A2,B,A | 0.027 | 2.64 | A22 | 31.232 | 32.059 | 31.571 | 28.629 | 2.918 | 2.588 | 5.864 | 7.156 | 10.848 | 7.154 | 9.080 | 13.717 | 0.079 | 0.130 | 0.243 |
| 11 | B,A,A2,A2,A,B | 0.033 | 2.64 | A1 | 31.468 | 31.344 | 31.640 | 29.476 | 3.146 | 2.740 | 5.974 | 7.010 | 10.882 | 7.370 | 8.973 | 13.534 | 0.080 | 0.126 | 0.242 |
| 11 | B,A,A2,A2,A,B | 0.033 | 2.64 | A2 | 30.323 | 30.877 | 30.873 | 28.405 | 2.939 | 2.602 | 5.794 | 7.268 | 11.070 | 7.099 | 9.151 | 13.672 | 0.082 | 0.127 | 0.243 |
| 11 | B,A,A2,A2,A,B | 0.033 | 2.64 | B1 | 31.419 | 32.275 | 31.636 | 30.991 | 3.075 | 2.948 | 5.793 | 6.893 | 10.959 | 6.997 | 8.831 | 13.490 | 0.078 | 0.125 | 0.243 |
| 11 | B,A,A2,A2,A,B | 0.033 | 2.64 | B2 | 32.264 | 32.353 | 32.782 | 30.482 | 3.322 | 2.797 | 5.944 | 7.041 | 11.086 | 7.362 | 8.971 | 13.817 | 0.079 | 0.124 | 0.242 |
| 11 | B,A,A2,A2,A,B | 0.033 | 2.64 | A21 | 31.297 | 31.782 | 32.280 | 29.145 | 3.271 | 2.491 | 6.032 | 7.094 | 11.383 | 7.459 | 8.833 | 13.918 | 0.081 | 0.127 | 0.245 |
| 11 | B,A,A2,A2,A,B | 0.033 | 2.64 | A22 | 30.622 | 30.672 | 30.611 | 29.454 | 3.040 | 2.848 | 6.008 | 7.015 | 11.222 | 7.324 | 8.958 | 13.709 | 0.082 | 0.126 | 0.242 |
| 12 | A2,A,B,B,A,A2 | 0.036 | 2.62 | A1 | 30.174 | 30.182 | 31.031 | 27.631 | 2.944 | 2.509 | 5.700 | 7.182 | 10.993 | 7.121 | 9.060 | 13.514 | 0.077 | 0.126 | 0.241 |
| 12 | A2,A,B,B,A,A2 | 0.036 | 2.62 | A2 | 31.308 | 31.739 | 31.611 | 29.437 | 3.058 | 2.559 | 5.799 | 7.185 | 11.179 | 7.122 | 8.972 | 13.791 | 0.076 | 0.133 | 0.251 |
| 12 | A2,A,B,B,A,A2 | 0.036 | 2.62 | B1 | 31.196 | 31.320 | 30.487 | 28.898 | 2.676 | 2.501 | 6.038 | 7.126 | 11.022 | 7.375 | 9.099 | 13.815 | 0.076 | 0.125 | 0.242 |
| 12 | A2,A,B,B,A,A2 | 0.036 | 2.62 | B2 | 31.136 | 31.638 | 31.193 | 30.211 | 3.068 | 2.546 | 5.985 | 7.169 | 11.028 | 7.352 | 9.082 | 13.824 | 0.079 | 0.126 | 0.244 |
| 12 | A2,A,B,B,A,A2 | 0.036 | 2.62 | A21 | 33.755 | 33.042 | 34.764 | 31.621 | 3.384 | 2.831 | 5.987 | 7.045 | 10.986 | 7.300 | 8.877 | 13.622 | 0.080 | 0.130 | 0.246 |
| 12 | A2,A,B,B,A,A2 | 0.036 | 2.62 | A22 | 30.362 | 31.184 | 30.507 | 28.528 | 2.941 | 2.575 | 6.077 | 7.070 | 11.052 | 7.402 | 9.151 | 13.587 | 0.078 | 0.128 | 0.244 |
| 13 | A2,B,A,A,B,A2 | 0.033 | 2.75 | A1 | 31.802 | 31.372 | 31.650 | 28.725 | 3.033 | 2.654 | 5.911 | 7.183 | 11.009 | 7.300 | 8.952 | 13.793 | 0.081 | 0.127 | 0.244 |
| 13 | A2,B,A,A,B,A2 | 0.033 | 2.75 | A2 | 30.773 | 31.854 | 32.362 | 30.017 | 3.104 | 2.582 | 5.893 | 7.093 | 10.982 | 7.397 | 8.870 | 13.745 | 0.083 | 0.130 | 0.246 |
| 13 | A2,B,A,A,B,A2 | 0.033 | 2.75 | B1 | 30.973 | 31.933 | 32.296 | 28.714 | 2.958 | 2.570 | 5.973 | 7.009 | 10.995 | 7.225 | 9.032 | 13.663 | 0.079 | 0.124 | 0.239 |
| 13 | A2,B,A,A,B,A2 | 0.033 | 2.75 | B2 | 30.436 | 30.428 | 30.828 | 27.744 | 2.798 | 2.300 | 5.815 | 7.242 | 11.034 | 7.316 | 8.865 | 13.699 | 0.078 | 0.125 | 0.240 |
| 13 | A2,B,A,A,B,A2 | 0.033 | 2.75 | A21 | 31.106 | 31.315 | 31.885 | 29.411 | 3.251 | 2.775 | 6.005 | 7.419 | 11.005 | 7.212 | 9.143 | 13.401 | 0.079 | 0.129 | 0.244 |
| 13 | A2,B,A,A,B,A2 | 0.033 | 2.75 | A22 | 31.001 | 31.698 | 30.735 | 28.890 | 2.947 | 2.634 | 5.967 | 7.001 | 10.988 | 7.217 | 8.974 | 13.730 | 0.081 | 0.127 | 0.244 |
| 14 | A,A2,B,B,A2,A | 0.033 | 2.78 | A1 | 31.022 | 31.961 | 32.030 | 29.035 | 3.147 | 2.590 | 5.859 | 7.119 | 11.438 | 7.053 | 8.915 | 13.801 | 0.077 | 0.127 | 0.242 |
| 14 | A,A2,B,B,A2,A | 0.033 | 2.78 | A2 | 30.665 | 31.047 | 30.356 | 28.550 | 2.958 | 2.734 | 5.981 | 7.184 | 10.974 | 7.631 | 8.992 | 13.426 | 0.081 | 0.128 | 0.244 |
| 14 | A,A2,B,B,A2,A | 0.033 | 2.78 | B1 | 30.240 | 30.030 | 31.171 | 28.383 | 3.028 | 2.700 | 5.737 | 7.074 | 11.238 | 7.190 | 9.092 | 13.893 | 0.076 | 0.127 | 0.241 |
| 14 | A,A2,B,B,A2,A | 0.033 | 2.78 | B2 | 31.304 | 31.549 | 30.943 | 29.048 | 2.780 | 2.634 | 5.989 | 7.065 | 11.395 | 7.176 | 9.003 | 14.052 | 0.078 | 0.126 | 0.244 |
| 14 | A,A2,B,B,A2,A | 0.033 | 2.78 | A21 | 30.903 | 31.738 | 31.999 | 28.814 | 3.120 | 2.727 | 5.999 | 7.012 | 11.298 | 7.463 | 8.902 | 13.791 | 0.079 | 0.126 | 0.243 |
| 14 | A,A2,B,B,A2,A | 0.033 | 2.78 | A22 | 31.425 | 31.592 | 32.176 | 29.970 | 3.151 | 2.747 | 5.896 | 6.964 | 10.886 | 7.231 | 8.968 | 13.597 | 0.081 | 0.125 | 0.242 |
| 15 | B,A2,A,A,A2,B | 0.039 | 2.87 | A1 | 30.580 | 31.796 | 31.115 | 29.390 | 3.017 | 2.656 | 5.941 | 6.857 | 11.179 | 7.231 | 8.861 | 14.038 | 0.077 | 0.125 | 0.243 |
| 15 | B,A2,A,A,A2,B | 0.039 | 2.87 | A2 | 30.910 | 31.466 | 30.692 | 28.651 | 2.754 | 2.588 | 5.720 | 7.242 | 10.966 | 6.963 | 9.031 | 13.791 | 0.078 | 0.128 | 0.242 |
| 15 | B,A2,A,A,A2,B | 0.039 | 2.87 | B1 | 31.114 | 31.982 | 31.815 | 29.428 | 2.904 | 2.651 | 6.017 | 7.275 | 11.106 | 7.216 | 8.967 | 13.840 | 0.078 | 0.126 | 0.241 |
| 15 | B,A2,A,A,A2,B | 0.039 | 2.87 | B2 | 30.798 | 31.599 | 31.484 | 29.549 | 2.888 | 2.658 | 5.985 | 7.059 | 11.065 | 7.358 | 8.895 | 13.727 | 0.079 | 0.123 | 0.239 |
| 15 | B,A2,A,A,A2,B | 0.039 | 2.87 | A21 | 31.196 | 31.805 | 31.302 | 28.869 | 2.828 | 2.632 | 5.874 | 7.181 | 11.120 | 7.357 | 8.986 | 13.910 | 0.077 | 0.126 | 0.245 |
| 15 | B,A2,A,A,A2,B | 0.039 | 2.87 | A22 | 30.762 | 30.572 | 31.236 | 28.986 | 2.769 | 2.588 | 5.985 | 6.990 | 11.032 | 7.293 | 8.871 | 13.449 | 0.080 | 0.125 | 0.245 |
| 16 | A,B,A2,A2,B,A | 0.029 | 2.87 | A1 | 31.840 | 31.143 | 30.886 | 29.246 | 3.107 | 2.605 | 5.520 | 7.102 | 10.829 | 7.084 | 8.970 | 13.517 | 0.077 | 0.127 | 0.243 |
| 16 | A,B,A2,A2,B,A | 0.029 | 2.87 | A2 | 29.905 | 30.480 | 29.507 | 29.224 | 2.925 | 2.958 | 5.937 | 7.035 | 11.141 | 7.199 | 9.032 | 14.250 | 0.082 | 0.130 | 0.246 |
| 16 | A,B,A2,A2,B,A | 0.029 | 2.87 | B1 | 31.992 | 31.054 | 31.845 | 27.864 | 3.134 | 2.417 | 5.979 | 7.176 | 10.912 | 7.254 | 8.947 | 13.511 | 0.080 | 0.125 | 0.239 |
| 16 | A,B,A2,A2,B,A | 0.029 | 2.87 | B2 | 30.835 | 31.359 | 31.142 | 28.603 | 3.079 | 2.505 | 5.943 | 7.105 | 11.874 | 7.222 | 8.966 | 14.104 | 0.081 | 0.125 | 0.240 |
| 16 | A,B,A2,A2,B,A | 0.029 | 2.87 | A21 | 31.046 | 31.230 | 31.097 | 28.533 | 2.748 | 2.294 | 5.896 | 7.214 | 10.980 | 6.942 | 9.053 | 13.721 | 0.080 | 0.130 | 0.241 |
| 16 | A,B,A2,A2,B,A | 0.029 | 2.87 | A22 | 31.154 | 31.184 | 32.010 | 28.102 | 3.119 | 2.724 | 5.988 | 7.325 | 11.008 | 7.459 | 8.946 | 13.750 | 0.079 | 0.127 | 0.241 |
| 17 | B,A,A2,A2,A,B | 0.034 | 2.76 | A1 | 31.182 | 31.520 | 31.157 | 28.373 | 2.973 | 2.610 | 5.882 | 6.873 | 11.248 | 7.375 | 8.861 | 13.698 | 0.080 | 0.128 | 0.244 |
| 17 | B,A,A2,A2,A,B | 0.034 | 2.76 | A2 | 31.827 | 31.816 | 32.241 | 29.570 | 3.213 | 2.642 | 5.862 | 6.976 | 11.116 | 7.031 | 9.024 | 13.691 | 0.080 | 0.126 | 0.245 |
| 17 | B,A,A2,A2,A,B | 0.034 | 2.76 | B1 | 31.309 | 31.637 | 31.485 | 29.190 | 2.936 | 2.575 | 6.136 | 7.211 | 11.198 | 7.512 | 9.044 | 13.921 | 0.079 | 0.124 | 0.243 |
| 17 | B,A,A2,A2,A,B | 0.034 | 2.76 | B2 | 31.357 | 31.553 | 31.369 | 29.201 | 2.945 | 2.734 | 6.087 | 6.988 | 11.426 | 7.263 | 8.870 | 13.591 | 0.076 | 0.125 | 0.245 |
| 17 | B,A,A2,A2,A,B | 0.034 | 2.76 | A21 | 30.432 | 30.916 | 30.890 | 29.883 | 2.912 | 2.745 | 6.010 | 7.233 | 11.284 | 7.265 | 9.014 | 13.771 | 0.079 | 0.126 | 0.243 |
| 17 | B,A,A2,A2,A,B | 0.034 | 2.76 | A22 | 30.841 | 31.191 | 31.780 | 29.102 | 3.060 | 2.828 | 5.617 | 7.144 | 11.195 | 7.170 | 8.901 | 13.658 | 0.077 | 0.126 | 0.246 |
| 18 | A2,A,B,B,A,A2 | 0.032 | 2.93 | A1 | 30.127 | 30.947 | 30.688 | 28.960 | 2.958 | 2.649 | 5.950 | 6.999 | 11.908 | 7.240 | 9.017 | 13.908 | 0.078 | 0.127 | 0.243 |
| 18 | A2,A,B,B,A,A2 | 0.032 | 2.93 | A2 | 31.232 | 31.537 | 31.171 | 29.071 | 2.955 | 2.530 | 5.815 | 6.932 | 11.119 | 7.113 | 9.014 | 13.883 | 0.077 | 0.127 | 0.243 |
| 18 | A2,A,B,B,A,A2 | 0.032 | 2.93 | B1 | 30.892 | 31.569 | 30.949 | 29.471 | 2.924 | 2.660 | 5.847 | 6.961 | 11.006 | 7.133 | 8.899 | 13.554 | 0.076 | 0.124 | 0.241 |
| 18 | A2,A,B,B,A,A2 | 0.032 | 2.93 | B2 | 30.626 | 31.445 | 31.374 | 28.959 | 3.080 | 2.534 | 6.068 | 6.998 | 11.170 | 7.338 | 8.963 | 13.928 | 0.084 | 0.126 | 0.240 |
| 18 | A2,A,B,B,A,A2 | 0.032 | 2.93 | A21 | 31.063 | 31.883 | 31.648 | 29.757 | 2.950 | 2.932 | 5.821 | 7.222 | 11.488 | 6.966 | 8.923 | 14.037 | 0.080 | 0.125 | 0.242 |
| 18 | A2,A,B,B,A,A2 | 0.032 | 2.93 | A22 | 31.277 | 30.881 | 31.929 | 28.638 | 2.983 | 2.609 | 5.789 | 7.183 | 11.026 | 7.202 | 9.096 | 13.826 | 0.081 | 0.130 | 0.244 |
| 19 | A2,B,A,A,B,A2 | 0.027 | 2.93 | A1 | 30.851 | 32.175 | 31.701 | 28.969 | 3.031 | 2.562 | 6.022 | 7.049 | 10.886 | 7.378 | 8.920 | 13.526 | 0.077 | 0.126 | 0.243 |
| 19 | A2,B,A,A,B,A2 | 0.027 | 2.93 | A2 | 30.742 | 31.325 | 30.951 | 28.978 | 2.928 | 2.636 | 5.947 | 6.971 | 10.972 | 7.388 | 8.896 | 13.283 | 0.080 | 0.125 | 0.242 |
| 19 | A2,B,A,A,B,A2 | 0.027 | 2.93 | B1 | 30.343 | 30.394 | 30.369 | 28.154 | 3.052 | 2.427 | 5.907 | 6.950 | 10.999 | 7.178 | 8.732 | 13.681 | 0.078 | 0.125 | 0.240 |
| 19 | A2,B,A,A,B,A2 | 0.027 | 2.93 | B2 | 31.167 | 31.008 | 32.321 | 28.477 | 3.188 | 2.611 | 6.012 | 7.054 | 11.466 | 7.355 | 8.963 | 13.816 | 0.077 | 0.127 | 0.240 |
| 19 | A2,B,A,A,B,A2 | 0.027 | 2.93 | A21 | 30.222 | 31.732 | 31.688 | 29.567 | 3.075 | 2.755 | 5.724 | 6.996 | 10.940 | 6.938 | 8.961 | 13.688 | 0.076 | 0.126 | 0.242 |
| 19 | A2,B,A,A,B,A2 | 0.027 | 2.93 | A22 | 31.912 | 31.752 | 30.758 | 29.262 | 2.805 | 2.624 | 6.058 | 7.191 | 10.947 | 7.396 | 9.038 | 13.666 | 0.081 | 0.125 | 0.245 |
| 20 | A,A2,B,B,A2,A | 0.030 | 2.81 | A1 | 36.271 | 35.860 | 36.272 | 33.350 | 3.402 | 2.963 | 5.788 | 7.076 | 11.307 | 6.978 | 9.004 | 13.841 | 0.081 | 0.127 | 0.241 |
| 20 | A,A2,B,B,A2,A | 0.030 | 2.81 | A2 | 31.014 | 30.102 | 31.684 | 30.458 | 3.098 | 2.879 | 5.792 | 6.976 | 11.120 | 7.239 | 8.991 | 13.556 | 0.077 | 0.126 | 0.240 |
| 20 | A,A2,B,B,A2,A | 0.030 | 2.81 | B1 | 30.930 | 32.044 | 31.440 | 29.372 | 2.802 | 2.730 | 5.835 | 7.285 | 11.060 | 7.266 | 9.334 | 13.594 | 0.077 | 0.126 | 0.241 |
| 20 | A,A2,B,B,A2,A | 0.030 | 2.81 | B2 | 31.866 | 31.634 | 31.658 | 28.860 | 2.997 | 2.491 | 5.606 | 7.103 | 11.182 | 7.284 | 9.097 | 13.828 | 0.078 | 0.127 | 0.239 |
| 20 | A,A2,B,B,A2,A | 0.030 | 2.81 | A21 | 30.773 | 30.724 | 31.164 | 29.847 | 2.793 | 2.742 | 5.558 | 7.136 | 11.037 | 6.913 | 8.999 | 13.598 | 0.083 | 0.128 | 0.246 |
| 20 | A,A2,B,B,A2,A | 0.030 | 2.81 | A22 | 30.754 | 31.784 | 31.853 | 28.704 | 3.174 | 2.486 | 5.946 | 7.161 | 11.137 | 7.337 | 8.907 | 13.733 | 0.080 | 0.127 | 0.244 |
| 21 | B,A2,A,A,A2,B | 0.037 | 2.81 | A1 | 30.946 | 31.931 | 32.051 | 28.756 | 3.170 | 2.579 | 5.699 | 7.068 | 10.954 | 7.144 | 8.939 | 13.593 | 0.076 | 0.125 | 0.242 |
| 21 | B,A2,A,A,A2,B | 0.037 | 2.81 | A2 | 31.480 | 31.534 | 31.000 | 29.177 | 2.970 | 2.678 | 5.755 | 7.053 | 11.310 | 7.260 | 8.887 | 13.774 | 0.077 | 0.128 | 0.244 |
| 21 | B,A2,A,A,A2,B | 0.037 | 2.81 | B1 | 29.939 | 30.975 | 30.644 | 29.357 | 2.733 | 2.549 | 5.885 | 7.163 | 11.113 | 7.249 | 9.139 | 13.730 | 0.082 | 0.127 | 0.241 |
| 21 | B,A2,A,A,A2,B | 0.037 | 2.81 | B2 | 31.515 | 31.222 | 30.873 | 29.359 | 2.953 | 2.489 | 5.846 | 7.253 | 10.943 | 7.280 | 9.159 | 13.657 | 0.079 | 0.126 | 0.240 |
| 21 | B,A2,A,A,A2,B | 0.037 | 2.81 | A21 | 30.779 | 31.341 | 31.058 | 29.891 | 2.840 | 2.627 | 6.131 | 7.098 | 11.005 | 7.544 | 8.951 | 13.846 | 0.079 | 0.126 | 0.247 |
| 21 | B,A2,A,A,A2,B | 0.037 | 2.81 | A22 | 30.907 | 31.516 | 31.537 | 29.816 | 2.899 | 2.577 | 5.865 | 7.076 | 11.048 | 7.200 | 8.974 | 13.320 | 0.077 | 0.128 | 0.248 |
| 22 | A,B,A2,A2,B,A | 0.036 | 3.13 | A1 | 30.285 | 31.030 | 31.385 | 28.303 | 3.073 | 2.555 | 5.890 | 7.065 | 10.971 | 7.231 | 8.843 | 13.586 | 0.078 | 0.125 | 0.241 |
| 22 | A,B,A2,A2,B,A | 0.036 | 3.13 | A2 | 31.833 | 32.432 | 32.278 | 29.610 | 3.447 | 2.691 | 5.796 | 7.099 | 11.005 | 7.102 | 8.908 | 13.605 | 0.079 | 0.128 | 0.247 |
| 22 | A,B,A2,A2,B,A | 0.036 | 3.13 | B1 | 31.366 | 32.100 | 31.915 | 29.428 | 2.996 | 2.778 | 6.067 | 7.016 | 10.801 | 7.330 | 8.967 | 13.857 | 0.077 | 0.125 | 0.242 |
| 22 | A,B,A2,A2,B,A | 0.036 | 3.13 | B2 | 31.200 | 32.159 | 30.986 | 29.251 | 2.758 | 2.711 | 6.126 | 7.210 | 10.992 | 7.449 | 8.954 | 13.783 | 0.082 | 0.126 | 0.241 |
| 22 | A,B,A2,A2,B,A | 0.036 | 3.13 | A21 | 30.650 | 31.314 | 32.043 | 28.649 | 3.085 | 2.453 | 5.897 | 7.175 | 11.083 | 7.340 | 9.141 | 13.529 | 0.079 | 0.126 | 0.241 |
| 22 | A,B,A2,A2,B,A | 0.036 | 3.13 | A22 | 31.870 | 32.284 | 31.597 | 28.803 | 2.888 | 2.629 | 5.801 | 7.220 | 10.746 | 7.017 | 8.956 | 13.261 | 0.076 | 0.126 | 0.240 |
| 23 | B,A,A2,A2,A,B | 0.034 | 3.13 | A1 | 31.531 | 32.429 | 33.102 | 31.183 | 3.374 | 3.003 | 5.901 | 6.920 | 11.368 | 7.359 | 8.778 | 13.904 | 0.081 | 0.126 | 0.241 |
| 23 | B,A,A2,A2,A,B | 0.034 | 3.13 | A2 | 30.733 | 31.391 | 31.535 | 29.061 | 3.122 | 2.605 | 5.924 | 7.356 | 11.572 | 7.339 | 8.959 | 13.760 | 0.078 | 0.126 | 0.249 |
| 23 | B,A,A2,A2,A,B | 0.034 | 3.13 | B1 | 32.254 | 32.258 | 31.660 | 30.216 | 2.835 | 2.728 | 6.046 | 7.147 | 11.302 | 7.486 | 9.048 | 13.912 | 0.081 | 0.127 | 0.241 |
| 23 | B,A,A2,A2,A,B | 0.034 | 3.13 | B2 | 30.912 | 32.330 | 32.319 | 30.171 | 3.011 | 2.961 | 6.114 | 7.211 | 11.058 | 7.385 | 8.972 | 13.714 | 0.080 | 0.126 | 0.238 |
| 23 | B,A,A2,A2,A,B | 0.034 | 3.13 | A21 | 30.078 | 31.524 | 31.327 | 28.287 | 3.052 | 2.521 | 5.886 | 7.361 | 11.221 | 7.200 | 9.207 | 13.710 | 0.078 | 0.126 | 0.246 |
| 23 | B,A,A2,A2,A,B | 0.034 | 3.13 | A22 | 30.937 | 31.029 | 31.259 | 29.323 | 2.722 | 2.602 | 5.963 | 7.091 | 11.361 | 7.204 | 8.799 | 13.705 | 0.084 | 0.128 | 0.243 |

## Lượt bỏ `path-b9-off2`: bảng tải (`parse.py --rows`, hai dòng đầu và bảng vòng)

24 vòng đủ 6 lần chạy (2 A, 2 B, 2 A2); vòng nhiễm: hai lần cùng loại chênh > 3 % (theo số đo) hoặc tải_ngoài >= 1.0 lõi (loadavg thô chỉ báo cáo)
Vòng tải_ngoài >= 1.0 (loại mọi số đo): 2/24 (14, 15)

| vòng | tải_ngoài (lõi) | loadavg thô | Δt s | CPU bench (lõi) | busy (lõi) | loại vì tải |
|---:|---:|---:|---:|---:|---:|---|
| 0 | 0.031 | 2.38 | 160.8 | 2.487 | 2.518 | không |
| 1 | 0.034 | 2.38 | 160.9 | 2.489 | 2.523 | không |
| 2 | 0.040 | 2.34 | 160.2 | 2.497 | 2.537 | không |
| 3 | 0.039 | 2.80 | 161.0 | 2.488 | 2.526 | không |
| 4 | 0.030 | 3.06 | 159.8 | 2.497 | 2.527 | không |
| 5 | 0.042 | 3.06 | 160.6 | 2.491 | 2.534 | không |
| 6 | 0.037 | 2.66 | 160.9 | 2.490 | 2.527 | không |
| 7 | 0.029 | 2.66 | 159.6 | 2.495 | 2.524 | không |
| 8 | 0.066 | 2.58 | 160.8 | 2.495 | 2.561 | không |
| 9 | 0.059 | 2.86 | 161.8 | 2.485 | 2.545 | không |
| 10 | 0.037 | 2.86 | 160.0 | 2.492 | 2.529 | không |
| 11 | 0.047 | 2.71 | 160.4 | 2.492 | 2.539 | không |
| 12 | 0.033 | 2.98 | 159.9 | 2.496 | 2.529 | không |
| 13 | 0.184 | 2.98 | 161.3 | 2.487 | 2.671 | không |
| 14 | 6.018 | 8.47 | 173.6 | 2.497 | 8.516 | có |
| 15 | 3.029 | 8.47 | 167.2 | 2.491 | 5.521 | có |
| 16 | 0.038 | 4.22 | 160.3 | 2.489 | 2.526 | không |
| 17 | 0.040 | 2.77 | 160.5 | 2.493 | 2.533 | không |
| 18 | 0.039 | 2.96 | 159.7 | 2.493 | 2.532 | không |
| 19 | 0.029 | 2.96 | 159.9 | 2.490 | 2.519 | không |
| 20 | 0.033 | 2.77 | 160.2 | 2.491 | 2.524 | không |
| 21 | 0.030 | 2.54 | 159.9 | 2.495 | 2.525 | không |
| 22 | 0.033 | 2.75 | 161.2 | 2.490 | 2.523 | không |
| 23 | 0.028 | 2.88 | 159.5 | 2.496 | 2.524 | không |

## Số thô đo lại `Off` lượt 1 (`pathb9-measure-off-1c`, `parse.py --rows`)

### Số thô (ms) từng lần chạy

| vòng | thứ tự | tải_ngoài | loadavg | lần | render:Off | render:Counters | render:Timings | render:GpuTimings | encode:Timings | encode:GpuTimings | vp:render:M0 | vp:render:M4 | vp:render:M15 | vp:render95:M0 | vp:render95:M4 | vp:render95:M15 | vp:encode:M0 | vp:encode:M4 | vp:encode:M15 |
|---|---|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 | A2,A,B,B,A,A2 | 0.064 | 2.42 | A1 | 30.868 | 31.215 | 31.094 | 28.806 | 2.841 | 2.716 | 5.864 | 7.161 | 11.121 | 7.410 | 9.000 | 13.767 | 0.077 | 0.128 | 0.242 |
| 0 | A2,A,B,B,A,A2 | 0.064 | 2.42 | A2 | 30.037 | 30.151 | 30.170 | 28.415 | 2.846 | 2.546 | 5.952 | 7.208 | 11.019 | 7.313 | 9.342 | 13.766 | 0.082 | 0.129 | 0.245 |
| 0 | A2,A,B,B,A,A2 | 0.064 | 2.42 | B1 | 31.714 | 32.189 | 31.865 | 29.268 | 2.940 | 2.545 | 5.979 | 7.403 | 10.988 | 7.048 | 8.987 | 13.624 | 0.077 | 0.129 | 0.242 |
| 0 | A2,A,B,B,A,A2 | 0.064 | 2.42 | B2 | 30.608 | 31.020 | 30.574 | 28.423 | 2.849 | 2.611 | 5.868 | 7.244 | 11.275 | 7.253 | 9.095 | 14.067 | 0.080 | 0.126 | 0.243 |
| 0 | A2,A,B,B,A,A2 | 0.064 | 2.42 | A21 | 31.512 | 31.089 | 31.205 | 28.669 | 2.905 | 2.652 | 6.448 | 7.155 | 11.005 | 7.682 | 9.033 | 13.629 | 0.082 | 0.128 | 0.242 |
| 0 | A2,A,B,B,A,A2 | 0.064 | 2.42 | A22 | 29.582 | 31.651 | 31.311 | 29.881 | 2.921 | 2.845 | 5.733 | 6.927 | 10.939 | 7.115 | 8.783 | 13.515 | 0.078 | 0.127 | 0.243 |
| 1 | A2,B,A,A,B,A2 | 0.070 | 2.72 | A1 | 30.182 | 30.353 | 31.286 | 28.040 | 2.999 | 2.611 | 6.001 | 7.117 | 10.908 | 7.367 | 9.003 | 13.730 | 0.086 | 0.132 | 0.245 |
| 1 | A2,B,A,A,B,A2 | 0.070 | 2.72 | A2 | 30.735 | 31.770 | 30.368 | 29.342 | 2.792 | 2.744 | 5.860 | 7.025 | 11.136 | 7.299 | 8.945 | 13.645 | 0.079 | 0.126 | 0.241 |
| 1 | A2,B,A,A,B,A2 | 0.070 | 2.72 | B1 | 30.767 | 31.052 | 31.885 | 29.739 | 3.091 | 2.601 | 5.904 | 6.921 | 10.872 | 7.293 | 8.885 | 13.594 | 0.076 | 0.126 | 0.241 |
| 1 | A2,B,A,A,B,A2 | 0.070 | 2.72 | B2 | 31.896 | 31.884 | 31.241 | 29.455 | 2.960 | 2.691 | 6.067 | 7.086 | 11.009 | 7.372 | 8.898 | 13.609 | 0.077 | 0.124 | 0.244 |
| 1 | A2,B,A,A,B,A2 | 0.070 | 2.72 | A21 | 31.118 | 31.744 | 31.661 | 29.362 | 3.002 | 2.610 | 5.721 | 7.019 | 11.017 | 7.003 | 9.082 | 13.643 | 0.078 | 0.126 | 0.244 |
| 1 | A2,B,A,A,B,A2 | 0.070 | 2.72 | A22 | 30.864 | 31.047 | 31.727 | 29.609 | 2.947 | 2.753 | 5.888 | 7.137 | 11.003 | 7.444 | 9.028 | 13.846 | 0.081 | 0.126 | 0.241 |
| 2 | A,A2,B,B,A2,A | 0.072 | 2.72 | A1 | 30.697 | 30.727 | 31.856 | 29.123 | 3.160 | 2.489 | 5.862 | 7.077 | 10.831 | 7.230 | 9.003 | 13.462 | 0.077 | 0.126 | 0.241 |
| 2 | A,A2,B,B,A2,A | 0.072 | 2.72 | A2 | 31.522 | 32.145 | 33.081 | 29.585 | 3.405 | 2.659 | 5.847 | 7.120 | 11.590 | 7.063 | 8.846 | 13.959 | 0.081 | 0.126 | 0.241 |
| 2 | A,A2,B,B,A2,A | 0.072 | 2.72 | B1 | 29.713 | 30.457 | 30.807 | 28.033 | 2.634 | 2.623 | 5.976 | 7.296 | 10.868 | 7.371 | 9.121 | 13.582 | 0.079 | 0.125 | 0.244 |
| 2 | A,A2,B,B,A2,A | 0.072 | 2.72 | B2 | 29.693 | 30.393 | 30.879 | 28.286 | 2.752 | 2.436 | 6.106 | 7.140 | 11.157 | 7.483 | 9.140 | 13.841 | 0.080 | 0.126 | 0.241 |
| 2 | A,A2,B,B,A2,A | 0.072 | 2.72 | A21 | 30.787 | 31.342 | 31.351 | 29.310 | 3.021 | 2.650 | 5.937 | 7.292 | 10.819 | 7.295 | 8.876 | 13.501 | 0.077 | 0.126 | 0.240 |
| 2 | A,A2,B,B,A2,A | 0.072 | 2.72 | A22 | 31.501 | 31.748 | 31.327 | 29.114 | 2.946 | 2.594 | 6.164 | 7.403 | 10.995 | 7.442 | 9.296 | 13.888 | 0.084 | 0.132 | 0.245 |
| 3 | B,A2,A,A,A2,B | 0.064 | 2.41 | A1 | 31.436 | 31.905 | 31.545 | 29.719 | 3.113 | 2.559 | 6.108 | 7.023 | 11.407 | 7.508 | 8.931 | 13.674 | 0.081 | 0.126 | 0.243 |
| 3 | B,A2,A,A,A2,B | 0.064 | 2.41 | A2 | 31.376 | 32.216 | 31.670 | 29.298 | 3.011 | 2.776 | 5.799 | 7.173 | 11.183 | 7.250 | 9.099 | 13.874 | 0.076 | 0.126 | 0.245 |
| 3 | B,A2,A,A,A2,B | 0.064 | 2.41 | B1 | 31.576 | 31.520 | 31.805 | 29.427 | 3.122 | 2.516 | 5.620 | 7.170 | 11.026 | 6.836 | 8.997 | 13.821 | 0.075 | 0.125 | 0.240 |
| 3 | B,A2,A,A,A2,B | 0.064 | 2.41 | B2 | 31.280 | 31.943 | 31.821 | 29.213 | 3.004 | 2.414 | 6.012 | 7.024 | 11.017 | 7.518 | 8.980 | 13.719 | 0.080 | 0.126 | 0.241 |
| 3 | B,A2,A,A,A2,B | 0.064 | 2.41 | A21 | 30.216 | 31.053 | 31.761 | 27.904 | 3.060 | 2.362 | 5.814 | 7.113 | 10.977 | 7.215 | 8.931 | 13.900 | 0.076 | 0.125 | 0.241 |
| 3 | B,A2,A,A,A2,B | 0.064 | 2.41 | A22 | 30.801 | 31.487 | 31.391 | 29.086 | 3.067 | 2.633 | 5.893 | 7.293 | 11.011 | 7.240 | 9.045 | 13.814 | 0.078 | 0.125 | 0.242 |
| 4 | A,B,A2,A2,B,A | 0.081 | 2.53 | A1 | 30.278 | 30.948 | 30.483 | 28.689 | 2.686 | 2.541 | 6.045 | 7.041 | 10.943 | 7.304 | 9.012 | 13.801 | 0.082 | 0.130 | 0.243 |
| 4 | A,B,A2,A2,B,A | 0.081 | 2.53 | A2 | 31.197 | 31.273 | 32.125 | 29.828 | 3.256 | 2.557 | 5.930 | 7.041 | 11.235 | 7.242 | 8.812 | 13.617 | 0.079 | 0.127 | 0.239 |
| 4 | A,B,A2,A2,B,A | 0.081 | 2.53 | B1 | 31.158 | 31.439 | 31.865 | 29.335 | 2.911 | 2.561 | 5.947 | 7.060 | 10.857 | 7.235 | 8.889 | 13.312 | 0.080 | 0.127 | 0.241 |
| 4 | A,B,A2,A2,B,A | 0.081 | 2.53 | B2 | 30.550 | 31.122 | 31.589 | 29.075 | 2.811 | 2.779 | 5.853 | 7.085 | 10.821 | 7.228 | 8.900 | 13.644 | 0.081 | 0.125 | 0.242 |
| 4 | A,B,A2,A2,B,A | 0.081 | 2.53 | A21 | 31.287 | 32.375 | 32.171 | 29.817 | 3.115 | 2.632 | 6.015 | 7.183 | 11.201 | 7.526 | 9.192 | 13.909 | 0.078 | 0.128 | 0.245 |
| 4 | A,B,A2,A2,B,A | 0.081 | 2.53 | A22 | 31.679 | 31.912 | 31.659 | 28.821 | 2.958 | 2.599 | 5.589 | 7.025 | 10.997 | 7.218 | 8.896 | 13.874 | 0.076 | 0.125 | 0.243 |
| 5 | B,A,A2,A2,A,B | 0.067 | 2.64 | A1 | 31.482 | 32.232 | 32.057 | 29.534 | 2.945 | 2.593 | 6.019 | 7.277 | 11.168 | 7.514 | 9.179 | 13.934 | 0.082 | 0.128 | 0.243 |
| 5 | B,A,A2,A2,A,B | 0.067 | 2.64 | A2 | 31.151 | 31.115 | 31.751 | 28.742 | 2.745 | 2.453 | 5.836 | 6.919 | 11.130 | 7.334 | 8.787 | 13.668 | 0.080 | 0.125 | 0.243 |
| 5 | B,A,A2,A2,A,B | 0.067 | 2.64 | B1 | 30.619 | 30.869 | 30.396 | 28.408 | 2.714 | 2.396 | 5.856 | 7.171 | 10.971 | 7.271 | 8.908 | 13.619 | 0.078 | 0.126 | 0.244 |
| 5 | B,A,A2,A2,A,B | 0.067 | 2.64 | B2 | 32.559 | 32.271 | 31.766 | 29.699 | 3.006 | 2.807 | 6.036 | 7.034 | 10.908 | 7.357 | 8.886 | 13.290 | 0.079 | 0.126 | 0.240 |
| 5 | B,A,A2,A2,A,B | 0.067 | 2.64 | A21 | 30.460 | 31.270 | 30.752 | 28.460 | 2.958 | 2.466 | 5.863 | 7.175 | 11.013 | 7.207 | 8.931 | 13.718 | 0.078 | 0.128 | 0.244 |
| 5 | B,A,A2,A2,A,B | 0.067 | 2.64 | A22 | 30.954 | 31.459 | 31.037 | 28.168 | 2.970 | 2.613 | 5.799 | 7.065 | 11.113 | 7.291 | 8.951 | 13.930 | 0.080 | 0.134 | 0.255 |
| 6 | A2,A,B,B,A,A2 | 0.076 | 2.79 | A1 | 31.246 | 31.751 | 30.777 | 29.669 | 2.839 | 2.323 | 5.980 | 7.169 | 11.201 | 7.357 | 9.249 | 13.701 | 0.080 | 0.127 | 0.247 |
| 6 | A2,A,B,B,A,A2 | 0.076 | 2.79 | A2 | 30.961 | 31.571 | 32.415 | 28.294 | 3.210 | 2.624 | 5.875 | 6.999 | 11.133 | 7.163 | 8.940 | 13.665 | 0.080 | 0.126 | 0.243 |
| 6 | A2,A,B,B,A,A2 | 0.076 | 2.79 | B1 | 31.224 | 30.668 | 31.696 | 29.454 | 2.988 | 2.633 | 5.804 | 7.080 | 11.119 | 7.267 | 8.879 | 13.852 | 0.077 | 0.123 | 0.239 |
| 6 | A2,A,B,B,A,A2 | 0.076 | 2.79 | B2 | 32.036 | 31.835 | 31.333 | 29.178 | 2.933 | 2.749 | 6.059 | 6.821 | 10.963 | 7.519 | 8.834 | 13.670 | 0.078 | 0.124 | 0.241 |
| 6 | A2,A,B,B,A,A2 | 0.076 | 2.79 | A21 | 31.390 | 30.342 | 31.859 | 29.779 | 3.021 | 2.837 | 5.949 | 7.367 | 11.057 | 7.335 | 8.893 | 13.786 | 0.079 | 0.129 | 0.242 |
| 6 | A2,A,B,B,A,A2 | 0.076 | 2.79 | A22 | 30.196 | 30.718 | 30.883 | 28.564 | 2.791 | 2.427 | 5.902 | 6.952 | 10.879 | 7.176 | 8.924 | 13.401 | 0.077 | 0.126 | 0.243 |
| 7 | A2,B,A,A,B,A2 | 0.072 | 2.79 | A1 | 31.172 | 31.391 | 30.814 | 29.995 | 2.807 | 2.907 | 5.831 | 7.145 | 11.099 | 7.081 | 8.932 | 13.732 | 0.076 | 0.124 | 0.243 |
| 7 | A2,B,A,A,B,A2 | 0.072 | 2.79 | A2 | 30.569 | 31.098 | 30.550 | 27.977 | 2.811 | 2.579 | 5.974 | 6.857 | 10.806 | 7.514 | 8.799 | 13.302 | 0.081 | 0.125 | 0.241 |
| 7 | A2,B,A,A,B,A2 | 0.072 | 2.79 | B1 | 31.622 | 32.457 | 32.066 | 29.026 | 3.022 | 2.642 | 5.915 | 7.214 | 10.923 | 7.233 | 9.172 | 13.555 | 0.080 | 0.126 | 0.241 |
| 7 | A2,B,A,A,B,A2 | 0.072 | 2.79 | B2 | 31.201 | 31.496 | 31.478 | 28.839 | 3.092 | 2.715 | 5.837 | 7.156 | 10.977 | 7.033 | 8.993 | 13.643 | 0.076 | 0.127 | 0.241 |
| 7 | A2,B,A,A,B,A2 | 0.072 | 2.79 | A21 | 30.848 | 31.952 | 31.923 | 29.716 | 3.220 | 2.620 | 5.871 | 6.926 | 10.912 | 7.314 | 8.900 | 13.694 | 0.080 | 0.124 | 0.242 |
| 7 | A2,B,A,A,B,A2 | 0.072 | 2.79 | A22 | 31.259 | 31.316 | 31.001 | 29.537 | 2.788 | 2.669 | 5.561 | 7.107 | 10.991 | 7.246 | 9.102 | 13.559 | 0.077 | 0.128 | 0.243 |
| 8 | A,A2,B,B,A2,A | 0.073 | 2.45 | A1 | 31.231 | 32.057 | 31.869 | 29.263 | 3.107 | 2.592 | 5.881 | 7.165 | 10.997 | 7.124 | 8.966 | 13.737 | 0.079 | 0.127 | 0.244 |
| 8 | A,A2,B,B,A2,A | 0.073 | 2.45 | A2 | 31.700 | 30.156 | 30.795 | 30.561 | 2.785 | 2.937 | 5.875 | 6.885 | 11.237 | 7.350 | 8.952 | 13.488 | 0.076 | 0.124 | 0.244 |
| 8 | A,A2,B,B,A2,A | 0.073 | 2.45 | B1 | 30.858 | 30.828 | 30.844 | 28.844 | 2.928 | 2.660 | 5.988 | 7.154 | 11.328 | 7.402 | 8.894 | 13.789 | 0.079 | 0.125 | 0.240 |
| 8 | A,A2,B,B,A2,A | 0.073 | 2.45 | B2 | 31.309 | 30.843 | 31.813 | 29.027 | 2.845 | 2.713 | 5.848 | 7.084 | 11.131 | 7.187 | 9.065 | 13.809 | 0.076 | 0.124 | 0.240 |
| 8 | A,A2,B,B,A2,A | 0.073 | 2.45 | A21 | 31.693 | 31.602 | 31.330 | 29.185 | 2.688 | 2.569 | 5.797 | 7.103 | 11.174 | 7.148 | 9.053 | 13.882 | 0.079 | 0.125 | 0.243 |
| 8 | A,A2,B,B,A2,A | 0.073 | 2.45 | A22 | 31.160 | 32.042 | 31.354 | 29.745 | 2.752 | 2.744 | 5.995 | 7.084 | 10.963 | 7.393 | 8.895 | 13.831 | 0.078 | 0.127 | 0.242 |
| 9 | B,A2,A,A,A2,B | 0.069 | 3.09 | A1 | 31.279 | 31.890 | 32.320 | 29.119 | 3.210 | 2.489 | 5.967 | 6.991 | 11.045 | 7.311 | 8.893 | 13.641 | 0.079 | 0.128 | 0.242 |
| 9 | B,A2,A,A,A2,B | 0.069 | 3.09 | A2 | 30.998 | 31.508 | 31.660 | 29.551 | 2.853 | 2.596 | 5.729 | 6.821 | 11.172 | 6.842 | 8.941 | 13.937 | 0.078 | 0.126 | 0.246 |
| 9 | B,A2,A,A,A2,B | 0.069 | 3.09 | B1 | 31.737 | 31.145 | 31.971 | 28.858 | 2.846 | 2.579 | 5.961 | 7.106 | 11.025 | 7.301 | 9.005 | 13.871 | 0.081 | 0.127 | 0.242 |
| 9 | B,A2,A,A,A2,B | 0.069 | 3.09 | B2 | 32.068 | 32.087 | 31.884 | 29.051 | 3.186 | 2.652 | 5.968 | 7.048 | 10.897 | 7.212 | 9.186 | 13.268 | 0.080 | 0.126 | 0.242 |
| 9 | B,A2,A,A,A2,B | 0.069 | 3.09 | A21 | 32.020 | 32.065 | 30.855 | 28.449 | 2.827 | 2.571 | 5.731 | 7.095 | 10.976 | 7.131 | 8.965 | 13.828 | 0.077 | 0.128 | 0.243 |
| 9 | B,A2,A,A,A2,B | 0.069 | 3.09 | A22 | 31.085 | 31.864 | 32.112 | 29.091 | 3.217 | 2.579 | 5.843 | 7.134 | 11.241 | 7.161 | 8.996 | 13.597 | 0.078 | 0.126 | 0.241 |
| 10 | A,B,A2,A2,B,A | 0.063 | 3.09 | A1 | 31.147 | 30.259 | 30.871 | 29.186 | 2.847 | 2.401 | 5.838 | 7.027 | 11.063 | 7.310 | 8.949 | 13.819 | 0.079 | 0.128 | 0.247 |
| 10 | A,B,A2,A2,B,A | 0.063 | 3.09 | A2 | 30.854 | 31.075 | 30.633 | 29.587 | 2.603 | 2.785 | 5.717 | 7.169 | 10.947 | 7.057 | 8.950 | 13.570 | 0.079 | 0.127 | 0.243 |
| 10 | A,B,A2,A2,B,A | 0.063 | 3.09 | B1 | 30.927 | 31.993 | 31.721 | 30.598 | 2.934 | 2.831 | 6.114 | 7.223 | 10.929 | 7.451 | 9.212 | 13.565 | 0.076 | 0.127 | 0.244 |
| 10 | A,B,A2,A2,B,A | 0.063 | 3.09 | B2 | 31.151 | 31.545 | 31.943 | 30.892 | 3.212 | 3.036 | 6.082 | 6.941 | 11.390 | 7.289 | 8.860 | 13.777 | 0.078 | 0.124 | 0.243 |
| 10 | A,B,A2,A2,B,A | 0.063 | 3.09 | A21 | 30.923 | 30.747 | 31.612 | 28.921 | 3.123 | 2.608 | 6.060 | 7.188 | 10.880 | 7.497 | 9.125 | 13.685 | 0.084 | 0.130 | 0.246 |
| 10 | A,B,A2,A2,B,A | 0.063 | 3.09 | A22 | 30.719 | 31.360 | 31.469 | 30.069 | 2.897 | 2.863 | 5.922 | 7.321 | 10.770 | 7.281 | 8.929 | 13.791 | 0.078 | 0.124 | 0.241 |
| 11 | B,A,A2,A2,A,B | 0.069 | 3.05 | A1 | 30.966 | 31.482 | 32.444 | 28.354 | 3.189 | 2.530 | 5.844 | 7.040 | 11.030 | 7.234 | 8.955 | 13.752 | 0.076 | 0.126 | 0.242 |
| 11 | B,A,A2,A2,A,B | 0.069 | 3.05 | A2 | 31.322 | 31.837 | 32.503 | 29.758 | 3.111 | 2.892 | 5.730 | 7.131 | 11.441 | 7.283 | 8.852 | 13.786 | 0.077 | 0.126 | 0.242 |
| 11 | B,A,A2,A2,A,B | 0.069 | 3.05 | B1 | 31.706 | 31.615 | 31.655 | 29.990 | 2.823 | 2.695 | 5.822 | 7.098 | 11.103 | 7.364 | 9.138 | 13.450 | 0.078 | 0.127 | 0.242 |
| 11 | B,A,A2,A2,A,B | 0.069 | 3.05 | B2 | 31.208 | 31.639 | 31.373 | 29.503 | 2.921 | 2.447 | 5.801 | 7.010 | 11.260 | 6.987 | 9.089 | 13.953 | 0.079 | 0.125 | 0.240 |
| 11 | B,A,A2,A2,A,B | 0.069 | 3.05 | A21 | 31.400 | 31.175 | 31.519 | 29.390 | 2.772 | 2.625 | 5.913 | 7.209 | 11.059 | 7.411 | 8.877 | 13.944 | 0.077 | 0.128 | 0.246 |
| 11 | B,A,A2,A2,A,B | 0.069 | 3.05 | A22 | 30.844 | 32.276 | 31.340 | 29.728 | 2.992 | 2.497 | 5.802 | 6.987 | 11.002 | 7.044 | 8.880 | 13.640 | 0.078 | 0.125 | 0.243 |
| 12 | A2,A,B,B,A,A2 | 0.061 | 3.05 | A1 | 31.068 | 31.783 | 31.537 | 29.791 | 2.884 | 2.793 | 5.985 | 7.062 | 11.131 | 7.417 | 8.968 | 14.055 | 0.078 | 0.125 | 0.245 |
| 12 | A2,A,B,B,A,A2 | 0.061 | 3.05 | A2 | 32.014 | 31.368 | 32.227 | 29.234 | 3.062 | 2.529 | 5.915 | 7.047 | 10.774 | 7.163 | 9.057 | 13.594 | 0.079 | 0.126 | 0.241 |
| 12 | A2,A,B,B,A,A2 | 0.061 | 3.05 | B1 | 30.844 | 31.728 | 31.827 | 29.751 | 2.993 | 2.817 | 5.968 | 7.176 | 11.045 | 7.312 | 9.082 | 13.811 | 0.077 | 0.125 | 0.242 |
| 12 | A2,A,B,B,A,A2 | 0.061 | 3.05 | B2 | 32.019 | 32.312 | 31.876 | 30.347 | 2.929 | 2.556 | 5.922 | 6.943 | 10.839 | 7.515 | 9.021 | 13.644 | 0.079 | 0.125 | 0.242 |
| 12 | A2,A,B,B,A,A2 | 0.061 | 3.05 | A21 | 31.662 | 31.750 | 31.894 | 30.058 | 3.051 | 2.819 | 5.861 | 7.335 | 11.086 | 7.055 | 9.004 | 13.744 | 0.082 | 0.129 | 0.242 |
| 12 | A2,A,B,B,A,A2 | 0.061 | 3.05 | A22 | 31.584 | 31.979 | 31.832 | 29.231 | 3.236 | 2.776 | 6.066 | 7.200 | 11.044 | 7.509 | 9.018 | 13.732 | 0.079 | 0.128 | 0.244 |
| 13 | A2,B,A,A,B,A2 | 0.059 | 2.64 | A1 | 31.194 | 30.564 | 30.932 | 28.493 | 2.945 | 2.464 | 5.956 | 7.334 | 11.049 | 7.451 | 9.050 | 13.893 | 0.081 | 0.128 | 0.245 |
| 13 | A2,B,A,A,B,A2 | 0.059 | 2.64 | A2 | 30.916 | 31.220 | 31.496 | 29.166 | 2.964 | 2.657 | 5.895 | 7.091 | 11.102 | 7.220 | 9.057 | 13.887 | 0.080 | 0.127 | 0.242 |
| 13 | A2,B,A,A,B,A2 | 0.059 | 2.64 | B1 | 31.491 | 32.089 | 31.229 | 29.616 | 2.836 | 2.717 | 5.841 | 7.068 | 10.909 | 6.925 | 8.832 | 13.637 | 0.078 | 0.125 | 0.245 |
| 13 | A2,B,A,A,B,A2 | 0.059 | 2.64 | B2 | 30.831 | 31.306 | 30.967 | 29.752 | 2.957 | 2.602 | 5.896 | 6.913 | 10.881 | 7.280 | 8.882 | 13.616 | 0.076 | 0.123 | 0.240 |
| 13 | A2,B,A,A,B,A2 | 0.059 | 2.64 | A21 | 30.519 | 31.740 | 31.751 | 29.711 | 3.119 | 2.626 | 5.944 | 6.996 | 11.015 | 7.177 | 8.884 | 13.643 | 0.079 | 0.126 | 0.239 |
| 13 | A2,B,A,A,B,A2 | 0.059 | 2.64 | A22 | 30.928 | 31.801 | 31.584 | 29.274 | 3.069 | 2.436 | 5.984 | 7.412 | 11.405 | 7.155 | 9.088 | 13.842 | 0.079 | 0.127 | 0.245 |
| 14 | A,A2,B,B,A2,A | 0.057 | 2.64 | A1 | 31.700 | 32.385 | 31.905 | 29.484 | 3.305 | 2.736 | 5.711 | 7.084 | 11.153 | 6.922 | 8.950 | 14.001 | 0.078 | 0.127 | 0.243 |
| 14 | A,A2,B,B,A2,A | 0.057 | 2.64 | A2 | 31.513 | 31.043 | 31.976 | 29.708 | 3.114 | 2.620 | 5.883 | 7.034 | 10.954 | 7.158 | 9.055 | 13.570 | 0.077 | 0.126 | 0.245 |
| 14 | A,A2,B,B,A2,A | 0.057 | 2.64 | B1 | 31.757 | 31.512 | 31.388 | 29.392 | 2.955 | 2.721 | 5.891 | 7.045 | 10.931 | 7.339 | 8.974 | 13.832 | 0.078 | 0.125 | 0.241 |
| 14 | A,A2,B,B,A2,A | 0.057 | 2.64 | B2 | 31.114 | 31.210 | 31.918 | 28.835 | 2.852 | 2.594 | 5.953 | 7.049 | 11.431 | 7.208 | 8.875 | 13.914 | 0.080 | 0.126 | 0.244 |
| 14 | A,A2,B,B,A2,A | 0.057 | 2.64 | A21 | 31.534 | 32.064 | 31.837 | 30.042 | 3.001 | 2.439 | 5.962 | 7.049 | 10.770 | 7.265 | 8.962 | 13.492 | 0.076 | 0.126 | 0.242 |
| 14 | A,A2,B,B,A2,A | 0.057 | 2.64 | A22 | 31.862 | 31.659 | 31.963 | 29.359 | 2.975 | 2.256 | 5.752 | 7.290 | 11.296 | 6.915 | 9.039 | 13.821 | 0.077 | 0.126 | 0.241 |
| 15 | B,A2,A,A,A2,B | 0.061 | 3.19 | A1 | 31.313 | 31.611 | 31.486 | 28.627 | 2.964 | 2.476 | 6.043 | 7.480 | 10.819 | 7.305 | 9.092 | 13.537 | 0.081 | 0.127 | 0.241 |
| 15 | B,A2,A,A,A2,B | 0.061 | 3.19 | A2 | 31.239 | 32.044 | 31.722 | 29.384 | 2.780 | 2.698 | 6.105 | 7.272 | 10.906 | 7.286 | 8.861 | 13.948 | 0.082 | 0.128 | 0.247 |
| 15 | B,A2,A,A,A2,B | 0.061 | 3.19 | B1 | 31.196 | 31.313 | 31.753 | 28.961 | 2.927 | 2.357 | 5.841 | 6.947 | 10.883 | 7.260 | 8.834 | 13.675 | 0.078 | 0.125 | 0.242 |
| 15 | B,A2,A,A,A2,B | 0.061 | 3.19 | B2 | 30.387 | 31.061 | 31.159 | 29.379 | 2.643 | 2.712 | 5.859 | 6.973 | 10.934 | 7.132 | 8.852 | 13.729 | 0.080 | 0.126 | 0.240 |
| 15 | B,A2,A,A,A2,B | 0.061 | 3.19 | A21 | 31.024 | 31.622 | 31.950 | 28.910 | 2.993 | 2.639 | 6.009 | 7.112 | 10.968 | 7.301 | 9.051 | 13.848 | 0.079 | 0.127 | 0.243 |
| 15 | B,A2,A,A,A2,B | 0.061 | 3.19 | A22 | 32.451 | 31.647 | 31.875 | 28.665 | 3.013 | 2.249 | 5.989 | 7.168 | 10.852 | 7.250 | 9.047 | 13.597 | 0.079 | 0.127 | 0.243 |
| 16 | A,B,A2,A2,B,A | 0.055 | 3.38 | A1 | 31.702 | 32.859 | 31.831 | 30.184 | 2.991 | 2.480 | 5.988 | 7.125 | 11.581 | 7.367 | 9.116 | 13.666 | 0.080 | 0.126 | 0.243 |
| 16 | A,B,A2,A2,B,A | 0.055 | 3.38 | A2 | 31.198 | 32.304 | 31.581 | 29.290 | 3.138 | 2.590 | 6.004 | 7.224 | 10.970 | 7.478 | 9.104 | 13.574 | 0.079 | 0.130 | 0.243 |
| 16 | A,B,A2,A2,B,A | 0.055 | 3.38 | B1 | 31.379 | 31.038 | 31.881 | 29.340 | 2.843 | 2.588 | 5.810 | 7.125 | 10.912 | 7.173 | 9.067 | 13.652 | 0.078 | 0.127 | 0.243 |
| 16 | A,B,A2,A2,B,A | 0.055 | 3.38 | B2 | 30.620 | 30.522 | 30.888 | 29.327 | 2.784 | 2.719 | 5.859 | 7.528 | 10.916 | 7.194 | 9.210 | 13.660 | 0.075 | 0.126 | 0.240 |
| 16 | A,B,A2,A2,B,A | 0.055 | 3.38 | A21 | 30.300 | 31.539 | 31.549 | 28.723 | 2.817 | 2.593 | 6.014 | 7.050 | 10.981 | 7.492 | 9.129 | 13.932 | 0.077 | 0.126 | 0.243 |
| 16 | A,B,A2,A2,B,A | 0.055 | 3.38 | A22 | 31.430 | 31.363 | 30.752 | 30.749 | 3.013 | 3.048 | 5.801 | 7.059 | 10.901 | 6.943 | 8.784 | 13.337 | 0.081 | 0.126 | 0.242 |
| 17 | B,A,A2,A2,A,B | 0.063 | 3.38 | A1 | 31.674 | 31.756 | 31.465 | 29.283 | 2.930 | 2.582 | 5.886 | 7.086 | 10.894 | 7.029 | 8.956 | 13.226 | 0.078 | 0.125 | 0.246 |
| 17 | B,A,A2,A2,A,B | 0.063 | 3.38 | A2 | 30.304 | 30.704 | 30.179 | 27.736 | 2.600 | 2.604 | 6.018 | 7.147 | 11.150 | 7.316 | 9.055 | 13.528 | 0.079 | 0.127 | 0.242 |
| 17 | B,A,A2,A2,A,B | 0.063 | 3.38 | B1 | 31.625 | 30.991 | 32.095 | 29.732 | 3.141 | 2.724 | 5.973 | 7.258 | 10.953 | 7.396 | 8.819 | 13.643 | 0.079 | 0.122 | 0.240 |
| 17 | B,A,A2,A2,A,B | 0.063 | 3.38 | B2 | 31.115 | 30.918 | 31.863 | 29.771 | 2.948 | 2.597 | 6.053 | 7.237 | 11.169 | 7.397 | 8.982 | 13.831 | 0.079 | 0.124 | 0.243 |
| 17 | B,A,A2,A2,A,B | 0.063 | 3.38 | A21 | 31.276 | 31.494 | 31.262 | 28.555 | 2.978 | 2.585 | 5.980 | 7.134 | 11.095 | 7.233 | 9.026 | 13.818 | 0.081 | 0.128 | 0.247 |
| 17 | B,A,A2,A2,A,B | 0.063 | 3.38 | A22 | 31.238 | 31.558 | 31.360 | 29.521 | 2.766 | 2.461 | 5.761 | 7.160 | 11.018 | 7.282 | 8.957 | 13.806 | 0.080 | 0.127 | 0.242 |
| 18 | A2,A,B,B,A,A2 | 0.060 | 3.10 | A1 | 31.222 | 32.133 | 31.939 | 28.665 | 3.069 | 2.532 | 5.903 | 6.975 | 10.923 | 7.355 | 8.858 | 13.563 | 0.078 | 0.125 | 0.246 |
| 18 | A2,A,B,B,A,A2 | 0.060 | 3.10 | A2 | 30.793 | 30.403 | 30.186 | 27.919 | 2.746 | 2.275 | 5.891 | 7.139 | 10.904 | 7.298 | 9.070 | 13.596 | 0.078 | 0.126 | 0.244 |
| 18 | A2,A,B,B,A,A2 | 0.060 | 3.10 | B1 | 31.155 | 31.785 | 31.540 | 29.616 | 2.964 | 2.462 | 5.859 | 7.170 | 10.983 | 7.495 | 9.120 | 13.565 | 0.079 | 0.123 | 0.241 |
| 18 | A2,A,B,B,A,A2 | 0.060 | 3.10 | B2 | 31.350 | 31.155 | 31.001 | 28.539 | 2.916 | 2.616 | 6.086 | 7.136 | 11.153 | 7.318 | 9.077 | 13.754 | 0.081 | 0.136 | 0.250 |
| 18 | A2,A,B,B,A,A2 | 0.060 | 3.10 | A21 | 30.973 | 31.009 | 31.467 | 29.409 | 2.770 | 2.759 | 6.020 | 7.208 | 11.031 | 7.361 | 8.965 | 13.780 | 0.083 | 0.130 | 0.249 |
| 18 | A2,A,B,B,A,A2 | 0.060 | 3.10 | A22 | 31.536 | 31.043 | 31.610 | 29.422 | 2.951 | 2.318 | 5.717 | 7.210 | 11.243 | 7.154 | 9.169 | 13.661 | 0.077 | 0.126 | 0.242 |
| 19 | A2,B,A,A,B,A2 | 0.065 | 3.29 | A1 | 30.784 | 31.624 | 31.845 | 30.030 | 2.970 | 2.617 | 5.856 | 6.900 | 10.976 | 7.424 | 8.889 | 13.669 | 0.078 | 0.126 | 0.248 |
| 19 | A2,B,A,A,B,A2 | 0.065 | 3.29 | A2 | 31.634 | 31.595 | 31.844 | 29.194 | 2.961 | 2.663 | 5.813 | 7.026 | 11.013 | 6.963 | 8.852 | 13.458 | 0.079 | 0.129 | 0.244 |
| 19 | A2,B,A,A,B,A2 | 0.065 | 3.29 | B1 | 31.521 | 31.727 | 32.408 | 28.309 | 2.951 | 2.574 | 6.100 | 6.984 | 11.196 | 7.487 | 8.852 | 13.795 | 0.080 | 0.124 | 0.244 |
| 19 | A2,B,A,A,B,A2 | 0.065 | 3.29 | B2 | 31.443 | 30.168 | 31.579 | 29.543 | 3.019 | 2.812 | 5.890 | 7.256 | 11.163 | 6.850 | 8.914 | 13.652 | 0.078 | 0.128 | 0.242 |
| 19 | A2,B,A,A,B,A2 | 0.065 | 3.29 | A21 | 31.131 | 30.974 | 31.591 | 29.472 | 3.051 | 2.665 | 6.015 | 7.162 | 10.969 | 7.315 | 8.992 | 13.859 | 0.078 | 0.127 | 0.244 |
| 19 | A2,B,A,A,B,A2 | 0.065 | 3.29 | A22 | 31.379 | 31.595 | 31.875 | 29.052 | 3.090 | 2.704 | 5.967 | 7.049 | 11.031 | 7.249 | 9.095 | 13.608 | 0.081 | 0.129 | 0.243 |
| 20 | A,A2,B,B,A2,A | 0.059 | 3.29 | A1 | 31.221 | 32.059 | 31.870 | 30.310 | 2.788 | 2.705 | 5.791 | 6.953 | 11.009 | 6.934 | 8.883 | 13.660 | 0.079 | 0.125 | 0.242 |
| 20 | A,A2,B,B,A2,A | 0.059 | 3.29 | A2 | 30.497 | 31.662 | 31.679 | 30.978 | 3.108 | 2.837 | 5.914 | 6.997 | 11.235 | 7.232 | 9.100 | 13.843 | 0.082 | 0.125 | 0.244 |
| 20 | A,A2,B,B,A2,A | 0.059 | 3.29 | B1 | 31.150 | 30.951 | 32.042 | 29.683 | 2.911 | 2.538 | 5.767 | 7.085 | 11.181 | 6.904 | 9.034 | 13.556 | 0.076 | 0.127 | 0.247 |
| 20 | A,A2,B,B,A2,A | 0.059 | 3.29 | B2 | 30.569 | 31.412 | 31.288 | 29.608 | 2.856 | 2.540 | 6.027 | 7.298 | 11.313 | 7.451 | 9.042 | 13.600 | 0.075 | 0.126 | 0.241 |
| 20 | A,A2,B,B,A2,A | 0.059 | 3.29 | A21 | 30.149 | 30.741 | 31.815 | 29.499 | 3.033 | 2.667 | 5.936 | 7.086 | 11.082 | 7.213 | 9.052 | 13.890 | 0.080 | 0.128 | 0.244 |
| 20 | A,A2,B,B,A2,A | 0.059 | 3.29 | A22 | 30.894 | 32.113 | 31.994 | 29.338 | 3.109 | 2.769 | 5.804 | 7.124 | 10.992 | 6.997 | 9.008 | 13.525 | 0.082 | 0.127 | 0.244 |
| 21 | B,A2,A,A,A2,B | 0.056 | 2.89 | A1 | 31.437 | 31.301 | 31.256 | 29.164 | 2.960 | 2.459 | 5.934 | 7.297 | 10.923 | 7.335 | 9.131 | 13.423 | 0.080 | 0.126 | 0.244 |
| 21 | B,A2,A,A,A2,B | 0.056 | 2.89 | A2 | 29.945 | 30.261 | 30.519 | 28.323 | 2.796 | 2.587 | 5.829 | 7.297 | 10.849 | 7.259 | 8.975 | 13.472 | 0.079 | 0.126 | 0.245 |
| 21 | B,A2,A,A,A2,B | 0.056 | 2.89 | B1 | 31.568 | 31.889 | 31.604 | 28.419 | 2.802 | 2.461 | 5.900 | 7.251 | 11.181 | 7.092 | 9.116 | 13.670 | 0.076 | 0.126 | 0.239 |
| 21 | B,A2,A,A,A2,B | 0.056 | 2.89 | B2 | 30.907 | 31.770 | 31.428 | 29.472 | 2.916 | 2.698 | 6.013 | 7.212 | 10.782 | 7.358 | 8.972 | 13.537 | 0.079 | 0.126 | 0.240 |
| 21 | B,A2,A,A,A2,B | 0.056 | 2.89 | A21 | 32.293 | 31.443 | 33.041 | 29.940 | 3.082 | 2.706 | 6.004 | 6.987 | 10.899 | 7.300 | 8.857 | 13.576 | 0.081 | 0.126 | 0.245 |
| 21 | B,A2,A,A,A2,B | 0.056 | 2.89 | A22 | 31.257 | 32.133 | 31.332 | 27.752 | 2.980 | 2.594 | 5.616 | 7.211 | 10.983 | 6.815 | 9.086 | 13.819 | 0.078 | 0.127 | 0.243 |
| 22 | A,B,A2,A2,B,A | 0.059 | 2.51 | A1 | 31.159 | 31.092 | 32.079 | 29.211 | 3.227 | 2.944 | 5.863 | 7.380 | 10.817 | 7.151 | 9.019 | 13.498 | 0.077 | 0.127 | 0.244 |
| 22 | A,B,A2,A2,B,A | 0.059 | 2.51 | A2 | 31.037 | 31.559 | 31.834 | 28.019 | 3.163 | 2.491 | 5.884 | 7.231 | 10.986 | 7.087 | 9.291 | 13.675 | 0.078 | 0.127 | 0.245 |
| 22 | A,B,A2,A2,B,A | 0.059 | 2.51 | B1 | 30.678 | 31.590 | 31.706 | 30.178 | 2.824 | 2.912 | 5.802 | 6.809 | 10.838 | 6.969 | 8.801 | 13.205 | 0.076 | 0.125 | 0.237 |
| 22 | A,B,A2,A2,B,A | 0.059 | 2.51 | B2 | 30.707 | 30.962 | 31.086 | 27.900 | 2.808 | 2.567 | 5.632 | 7.062 | 10.801 | 7.119 | 8.780 | 13.636 | 0.078 | 0.128 | 0.241 |
| 22 | A,B,A2,A2,B,A | 0.059 | 2.51 | A21 | 31.919 | 30.564 | 31.261 | 29.427 | 2.772 | 2.610 | 5.950 | 7.537 | 11.178 | 7.350 | 8.976 | 13.956 | 0.077 | 0.127 | 0.246 |
| 22 | A,B,A2,A2,B,A | 0.059 | 2.51 | A22 | 30.268 | 31.902 | 31.971 | 30.367 | 2.980 | 2.592 | 5.898 | 7.252 | 10.798 | 7.235 | 9.111 | 13.648 | 0.081 | 0.129 | 0.244 |
| 23 | B,A,A2,A2,A,B | 0.053 | 2.38 | A1 | 30.419 | 31.152 | 30.820 | 29.465 | 2.730 | 2.664 | 5.935 | 7.233 | 10.935 | 7.187 | 9.016 | 13.702 | 0.082 | 0.128 | 0.245 |
| 23 | B,A,A2,A2,A,B | 0.053 | 2.38 | A2 | 31.001 | 32.019 | 32.504 | 30.549 | 3.190 | 2.486 | 5.954 | 7.173 | 11.120 | 7.240 | 8.982 | 13.802 | 0.081 | 0.126 | 0.240 |
| 23 | B,A,A2,A2,A,B | 0.053 | 2.38 | B1 | 30.956 | 31.719 | 31.071 | 29.245 | 2.832 | 2.626 | 6.077 | 7.088 | 11.127 | 7.512 | 8.947 | 13.767 | 0.079 | 0.125 | 0.243 |
| 23 | B,A,A2,A2,A,B | 0.053 | 2.38 | B2 | 30.570 | 32.113 | 30.985 | 28.535 | 2.920 | 2.585 | 5.794 | 7.183 | 11.062 | 7.000 | 9.166 | 14.010 | 0.079 | 0.127 | 0.243 |
| 23 | B,A,A2,A2,A,B | 0.053 | 2.38 | A21 | 30.833 | 30.315 | 30.754 | 28.123 | 2.952 | 2.491 | 5.912 | 7.266 | 11.129 | 7.104 | 9.074 | 13.806 | 0.081 | 0.130 | 0.245 |
| 23 | B,A,A2,A2,A,B | 0.053 | 2.38 | A22 | 31.494 | 31.672 | 31.033 | 29.461 | 2.839 | 2.666 | 5.718 | 7.221 | 11.107 | 7.198 | 8.978 | 13.686 | 0.079 | 0.127 | 0.243 |

## Số thô đo lại `Off` lượt 2 (`pathb9-measure-off-2b`, `parse.py --rows`)

### Số thô (ms) từng lần chạy

| vòng | thứ tự | tải_ngoài | loadavg | lần | render:Off | render:Counters | render:Timings | render:GpuTimings | encode:Timings | encode:GpuTimings | vp:render:M0 | vp:render:M4 | vp:render:M15 | vp:render95:M0 | vp:render95:M4 | vp:render95:M15 | vp:encode:M0 | vp:encode:M4 | vp:encode:M15 |
|---|---|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 | A2,A,B,B,A,A2 | 0.057 | 1.86 | A1 | 31.635 | 31.907 | 31.931 | 29.706 | 3.028 | 2.489 | 6.071 | 7.057 | 11.117 | 7.241 | 9.048 | 13.818 | 0.081 | 0.124 | 0.243 |
| 0 | A2,A,B,B,A,A2 | 0.057 | 1.86 | A2 | 31.107 | 31.549 | 30.554 | 29.660 | 2.767 | 2.674 | 5.858 | 6.938 | 10.945 | 7.071 | 8.870 | 13.693 | 0.079 | 0.125 | 0.242 |
| 0 | A2,A,B,B,A,A2 | 0.057 | 1.86 | B1 | 31.616 | 31.370 | 31.570 | 30.294 | 3.097 | 2.887 | 6.030 | 7.137 | 10.871 | 7.325 | 9.173 | 13.602 | 0.078 | 0.124 | 0.240 |
| 0 | A2,A,B,B,A,A2 | 0.057 | 1.86 | B2 | 31.219 | 32.164 | 31.476 | 29.652 | 3.018 | 2.660 | 6.047 | 7.066 | 10.949 | 7.357 | 8.887 | 13.700 | 0.077 | 0.124 | 0.240 |
| 0 | A2,A,B,B,A,A2 | 0.057 | 1.86 | A21 | 30.602 | 30.966 | 30.400 | 28.766 | 2.703 | 2.574 | 5.876 | 7.173 | 10.930 | 7.085 | 8.896 | 13.731 | 0.077 | 0.126 | 0.244 |
| 0 | A2,A,B,B,A,A2 | 0.057 | 1.86 | A22 | 31.436 | 31.049 | 31.124 | 29.267 | 2.673 | 2.581 | 6.072 | 7.291 | 11.076 | 7.381 | 9.185 | 13.510 | 0.082 | 0.129 | 0.243 |
| 1 | A2,B,A,A,B,A2 | 0.061 | 2.33 | A1 | 31.284 | 32.353 | 32.411 | 28.982 | 3.108 | 2.632 | 5.890 | 6.962 | 10.902 | 7.683 | 8.862 | 13.386 | 0.080 | 0.125 | 0.243 |
| 1 | A2,B,A,A,B,A2 | 0.061 | 2.33 | A2 | 30.599 | 31.454 | 30.107 | 28.292 | 2.760 | 2.633 | 5.920 | 7.076 | 11.297 | 7.165 | 9.172 | 14.167 | 0.077 | 0.127 | 0.242 |
| 1 | A2,B,A,A,B,A2 | 0.061 | 2.33 | B1 | 31.046 | 31.399 | 31.205 | 29.426 | 2.861 | 2.807 | 5.590 | 6.952 | 11.080 | 6.769 | 8.722 | 13.824 | 0.077 | 0.125 | 0.241 |
| 1 | A2,B,A,A,B,A2 | 0.061 | 2.33 | B2 | 31.526 | 31.909 | 31.498 | 30.299 | 2.960 | 2.732 | 5.724 | 7.301 | 10.942 | 7.235 | 9.107 | 13.668 | 0.078 | 0.127 | 0.242 |
| 1 | A2,B,A,A,B,A2 | 0.061 | 2.33 | A21 | 30.928 | 31.559 | 31.426 | 30.212 | 2.894 | 2.869 | 5.978 | 7.138 | 10.848 | 7.285 | 9.118 | 13.562 | 0.078 | 0.126 | 0.239 |
| 1 | A2,B,A,A,B,A2 | 0.061 | 2.33 | A22 | 31.752 | 31.759 | 32.145 | 29.929 | 3.287 | 3.049 | 5.966 | 6.996 | 10.879 | 7.396 | 9.028 | 13.528 | 0.078 | 0.126 | 0.241 |
| 2 | A,A2,B,B,A2,A | 0.059 | 2.55 | A1 | 31.711 | 31.918 | 31.915 | 29.601 | 3.285 | 2.851 | 5.952 | 7.159 | 10.997 | 7.287 | 9.038 | 13.717 | 0.082 | 0.127 | 0.240 |
| 2 | A,A2,B,B,A2,A | 0.059 | 2.55 | A2 | 31.391 | 31.319 | 31.132 | 30.180 | 2.968 | 2.615 | 5.914 | 7.100 | 11.002 | 7.288 | 8.935 | 13.763 | 0.082 | 0.127 | 0.240 |
| 2 | A,A2,B,B,A2,A | 0.059 | 2.55 | B1 | 31.638 | 32.138 | 30.767 | 29.853 | 2.615 | 2.728 | 5.741 | 7.071 | 10.940 | 7.227 | 9.042 | 13.643 | 0.077 | 0.128 | 0.241 |
| 2 | A,A2,B,B,A2,A | 0.059 | 2.55 | B2 | 30.763 | 31.426 | 31.709 | 30.064 | 3.087 | 2.729 | 5.918 | 7.256 | 10.887 | 7.468 | 9.241 | 13.694 | 0.077 | 0.125 | 0.241 |
| 2 | A,A2,B,B,A2,A | 0.059 | 2.55 | A21 | 31.271 | 31.131 | 30.545 | 29.035 | 2.710 | 2.608 | 5.902 | 7.207 | 10.844 | 7.248 | 9.024 | 13.718 | 0.077 | 0.125 | 0.241 |
| 2 | A,A2,B,B,A2,A | 0.059 | 2.55 | A22 | 31.253 | 31.865 | 31.237 | 29.131 | 3.079 | 2.401 | 5.856 | 6.946 | 11.113 | 7.330 | 8.983 | 13.539 | 0.079 | 0.126 | 0.241 |
| 3 | B,A2,A,A,A2,B | 0.080 | 2.55 | A1 | 31.372 | 31.644 | 31.455 | 29.702 | 2.961 | 2.603 | 5.885 | 7.015 | 11.019 | 7.229 | 8.874 | 13.719 | 0.082 | 0.127 | 0.243 |
| 3 | B,A2,A,A,A2,B | 0.080 | 2.55 | A2 | 31.007 | 31.291 | 31.445 | 30.381 | 2.807 | 2.751 | 5.906 | 7.739 | 11.134 | 7.356 | 9.157 | 14.011 | 0.077 | 0.127 | 0.242 |
| 3 | B,A2,A,A,A2,B | 0.080 | 2.55 | B1 | 32.137 | 31.563 | 32.232 | 29.802 | 3.176 | 2.608 | 5.874 | 7.192 | 10.969 | 7.377 | 9.057 | 13.651 | 0.077 | 0.126 | 0.240 |
| 3 | B,A2,A,A,A2,B | 0.080 | 2.55 | B2 | 31.288 | 31.734 | 31.364 | 29.551 | 3.040 | 2.565 | 5.991 | 7.505 | 11.893 | 7.209 | 9.585 | 14.293 | 0.078 | 0.129 | 0.246 |
| 3 | B,A2,A,A,A2,B | 0.080 | 2.55 | A21 | 31.231 | 30.960 | 31.656 | 29.522 | 2.982 | 2.809 | 5.844 | 7.013 | 11.040 | 7.450 | 8.952 | 13.791 | 0.081 | 0.128 | 0.242 |
| 3 | B,A2,A,A,A2,B | 0.080 | 2.55 | A22 | 31.504 | 31.307 | 31.805 | 29.292 | 3.162 | 2.722 | 5.987 | 7.103 | 11.242 | 7.241 | 9.049 | 13.660 | 0.080 | 0.127 | 0.243 |
| 4 | A,B,A2,A2,B,A | 0.072 | 2.47 | A1 | 31.125 | 31.864 | 31.843 | 29.106 | 2.968 | 2.342 | 6.187 | 7.192 | 11.637 | 7.376 | 9.111 | 14.251 | 0.081 | 0.126 | 0.242 |
| 4 | A,B,A2,A2,B,A | 0.072 | 2.47 | A2 | 30.121 | 31.132 | 31.536 | 29.174 | 3.035 | 2.777 | 5.917 | 7.008 | 10.923 | 7.222 | 8.816 | 13.533 | 0.077 | 0.127 | 0.243 |
| 4 | A,B,A2,A2,B,A | 0.072 | 2.47 | B1 | 31.640 | 32.232 | 32.579 | 28.879 | 3.004 | 2.479 | 6.063 | 7.303 | 11.071 | 7.300 | 9.012 | 13.917 | 0.078 | 0.126 | 0.243 |
| 4 | A,B,A2,A2,B,A | 0.072 | 2.47 | B2 | 30.982 | 30.802 | 31.973 | 28.933 | 2.951 | 2.619 | 5.856 | 7.115 | 11.220 | 7.293 | 8.965 | 14.047 | 0.080 | 0.125 | 0.242 |
| 4 | A,B,A2,A2,B,A | 0.072 | 2.47 | A21 | 31.418 | 30.824 | 31.957 | 29.098 | 3.168 | 2.783 | 6.028 | 7.363 | 11.314 | 7.010 | 9.166 | 14.154 | 0.081 | 0.130 | 0.248 |
| 4 | A,B,A2,A2,B,A | 0.072 | 2.47 | A22 | 31.875 | 31.812 | 32.059 | 29.952 | 2.985 | 2.780 | 6.122 | 6.990 | 10.887 | 7.511 | 8.889 | 13.802 | 0.081 | 0.126 | 0.244 |
| 5 | B,A,A2,A2,A,B | 0.068 | 2.85 | A1 | 31.175 | 31.864 | 31.207 | 29.444 | 2.959 | 2.656 | 5.804 | 7.403 | 11.045 | 7.180 | 9.138 | 13.707 | 0.079 | 0.125 | 0.242 |
| 5 | B,A,A2,A2,A,B | 0.068 | 2.85 | A2 | 31.008 | 31.681 | 31.397 | 29.905 | 2.843 | 2.786 | 5.868 | 7.083 | 11.075 | 7.330 | 9.026 | 13.668 | 0.080 | 0.128 | 0.241 |
| 5 | B,A,A2,A2,A,B | 0.068 | 2.85 | B1 | 31.299 | 32.291 | 31.278 | 29.570 | 3.115 | 2.559 | 5.872 | 6.946 | 11.209 | 7.259 | 8.913 | 13.696 | 0.081 | 0.126 | 0.241 |
| 5 | B,A,A2,A2,A,B | 0.068 | 2.85 | B2 | 30.978 | 31.060 | 31.358 | 29.126 | 2.832 | 2.571 | 5.666 | 7.142 | 11.090 | 6.761 | 8.981 | 13.835 | 0.080 | 0.126 | 0.241 |
| 5 | B,A,A2,A2,A,B | 0.068 | 2.85 | A21 | 30.299 | 30.806 | 31.207 | 28.843 | 3.049 | 2.607 | 5.910 | 7.005 | 11.085 | 7.204 | 8.882 | 13.692 | 0.077 | 0.125 | 0.246 |
| 5 | B,A,A2,A2,A,B | 0.068 | 2.85 | A22 | 30.313 | 30.547 | 31.050 | 29.053 | 2.945 | 2.594 | 6.099 | 7.299 | 11.101 | 7.452 | 9.246 | 13.786 | 0.081 | 0.129 | 0.243 |
| 6 | A2,A,B,B,A,A2 | 0.073 | 3.30 | A1 | 31.273 | 31.937 | 31.651 | 29.625 | 2.966 | 2.633 | 5.738 | 7.164 | 10.874 | 6.992 | 9.100 | 13.600 | 0.079 | 0.126 | 0.242 |
| 6 | A2,A,B,B,A,A2 | 0.073 | 3.30 | A2 | 30.934 | 31.185 | 31.434 | 29.484 | 3.031 | 2.768 | 5.932 | 7.007 | 10.982 | 7.375 | 8.784 | 13.470 | 0.077 | 0.126 | 0.244 |
| 6 | A2,A,B,B,A,A2 | 0.073 | 3.30 | B1 | 30.606 | 31.749 | 31.180 | 28.871 | 2.757 | 2.299 | 5.937 | 7.073 | 11.255 | 7.264 | 9.093 | 13.665 | 0.078 | 0.127 | 0.242 |
| 6 | A2,A,B,B,A,A2 | 0.073 | 3.30 | B2 | 32.046 | 32.317 | 31.797 | 29.138 | 2.954 | 2.557 | 5.850 | 7.190 | 10.967 | 7.065 | 9.171 | 13.472 | 0.076 | 0.124 | 0.245 |
| 6 | A2,A,B,B,A,A2 | 0.073 | 3.30 | A21 | 31.378 | 31.788 | 31.957 | 29.879 | 3.080 | 2.708 | 5.953 | 7.129 | 11.000 | 7.264 | 8.896 | 13.734 | 0.081 | 0.126 | 0.243 |
| 6 | A2,A,B,B,A,A2 | 0.073 | 3.30 | A22 | 30.579 | 31.548 | 32.197 | 28.590 | 3.098 | 2.582 | 5.879 | 7.146 | 11.057 | 7.224 | 8.910 | 13.510 | 0.077 | 0.125 | 0.241 |
| 7 | A2,B,A,A,B,A2 | 0.065 | 3.30 | A1 | 30.719 | 31.857 | 31.742 | 29.092 | 3.008 | 2.606 | 5.925 | 7.326 | 10.919 | 7.259 | 9.001 | 13.607 | 0.081 | 0.129 | 0.241 |
| 7 | A2,B,A,A,B,A2 | 0.065 | 3.30 | A2 | 30.925 | 31.709 | 31.248 | 29.244 | 2.926 | 2.593 | 5.868 | 6.969 | 10.945 | 7.144 | 8.968 | 13.400 | 0.077 | 0.126 | 0.242 |
| 7 | A2,B,A,A,B,A2 | 0.065 | 3.30 | B1 | 30.687 | 31.102 | 31.346 | 29.128 | 2.909 | 2.494 | 5.965 | 7.416 | 11.280 | 7.365 | 9.424 | 14.401 | 0.078 | 0.127 | 0.243 |
| 7 | A2,B,A,A,B,A2 | 0.065 | 3.30 | B2 | 31.338 | 31.395 | 31.111 | 29.243 | 2.917 | 2.725 | 5.989 | 7.158 | 11.084 | 7.251 | 9.085 | 13.811 | 0.077 | 0.126 | 0.245 |
| 7 | A2,B,A,A,B,A2 | 0.065 | 3.30 | A21 | 32.583 | 31.744 | 31.025 | 28.993 | 2.792 | 2.500 | 5.884 | 7.107 | 11.107 | 7.248 | 8.953 | 13.853 | 0.078 | 0.127 | 0.247 |
| 7 | A2,B,A,A,B,A2 | 0.065 | 3.30 | A22 | 31.396 | 32.330 | 32.813 | 29.026 | 3.490 | 2.559 | 5.824 | 7.282 | 11.217 | 7.113 | 9.107 | 13.954 | 0.077 | 0.126 | 0.243 |
| 8 | A,A2,B,B,A2,A | 0.072 | 2.87 | A1 | 31.248 | 31.666 | 31.607 | 29.167 | 3.185 | 2.529 | 5.915 | 7.181 | 11.122 | 7.136 | 9.091 | 14.079 | 0.078 | 0.125 | 0.246 |
| 8 | A,A2,B,B,A2,A | 0.072 | 2.87 | A2 | 31.644 | 30.932 | 31.928 | 29.327 | 3.204 | 2.765 | 6.011 | 7.240 | 11.084 | 7.229 | 9.153 | 13.647 | 0.078 | 0.128 | 0.244 |
| 8 | A,A2,B,B,A2,A | 0.072 | 2.87 | B1 | 31.401 | 30.635 | 32.158 | 28.867 | 3.002 | 2.533 | 5.987 | 7.247 | 10.961 | 7.220 | 8.940 | 13.516 | 0.081 | 0.127 | 0.244 |
| 8 | A,A2,B,B,A2,A | 0.072 | 2.87 | B2 | 31.814 | 31.617 | 30.954 | 28.809 | 2.782 | 2.679 | 5.909 | 6.986 | 10.993 | 7.239 | 9.046 | 13.755 | 0.086 | 0.135 | 0.253 |
| 8 | A,A2,B,B,A2,A | 0.072 | 2.87 | A21 | 30.945 | 31.481 | 31.791 | 29.754 | 3.086 | 2.833 | 5.991 | 7.036 | 11.198 | 7.344 | 9.082 | 13.717 | 0.081 | 0.125 | 0.240 |
| 8 | A,A2,B,B,A2,A | 0.072 | 2.87 | A22 | 30.850 | 31.278 | 31.511 | 29.138 | 3.036 | 2.533 | 5.876 | 7.045 | 11.055 | 7.246 | 8.933 | 13.632 | 0.081 | 0.127 | 0.243 |
| 9 | B,A2,A,A,A2,B | 0.067 | 2.86 | A1 | 31.827 | 30.987 | 31.415 | 28.650 | 2.881 | 2.576 | 5.878 | 7.137 | 11.493 | 7.435 | 9.149 | 13.797 | 0.078 | 0.126 | 0.243 |
| 9 | B,A2,A,A,A2,B | 0.067 | 2.86 | A2 | 30.642 | 31.374 | 31.782 | 29.245 | 3.041 | 2.759 | 5.911 | 6.923 | 11.105 | 7.271 | 8.783 | 13.777 | 0.081 | 0.127 | 0.244 |
| 9 | B,A2,A,A,A2,B | 0.067 | 2.86 | B1 | 30.226 | 31.160 | 30.227 | 29.633 | 2.831 | 2.865 | 5.839 | 7.084 | 11.055 | 7.216 | 8.980 | 13.408 | 0.076 | 0.125 | 0.241 |
| 9 | B,A2,A,A,A2,B | 0.067 | 2.86 | B2 | 30.531 | 31.073 | 31.267 | 28.353 | 3.121 | 2.420 | 5.794 | 7.093 | 11.224 | 6.908 | 8.872 | 13.758 | 0.076 | 0.125 | 0.241 |
| 9 | B,A2,A,A,A2,B | 0.067 | 2.86 | A21 | 31.850 | 30.929 | 32.236 | 28.657 | 2.946 | 2.592 | 5.963 | 7.137 | 10.976 | 7.328 | 9.044 | 13.922 | 0.081 | 0.127 | 0.244 |
| 9 | B,A2,A,A,A2,B | 0.067 | 2.86 | A22 | 30.485 | 30.813 | 31.489 | 28.770 | 3.096 | 2.472 | 5.883 | 7.071 | 11.055 | 7.153 | 8.897 | 13.814 | 0.080 | 0.127 | 0.241 |
| 10 | A,B,A2,A2,B,A | 0.070 | 2.49 | A1 | 31.140 | 30.285 | 30.978 | 29.818 | 2.803 | 2.956 | 5.717 | 7.265 | 11.078 | 7.106 | 9.163 | 13.580 | 0.080 | 0.128 | 0.242 |
| 10 | A,B,A2,A2,B,A | 0.070 | 2.49 | A2 | 31.634 | 31.959 | 30.841 | 28.711 | 2.793 | 2.635 | 6.043 | 7.123 | 11.027 | 7.392 | 9.135 | 13.756 | 0.081 | 0.126 | 0.242 |
| 10 | A,B,A2,A2,B,A | 0.070 | 2.49 | B1 | 30.855 | 30.469 | 31.499 | 29.301 | 3.131 | 2.465 | 5.823 | 7.123 | 10.835 | 7.271 | 8.926 | 13.603 | 0.075 | 0.128 | 0.244 |
| 10 | A,B,A2,A2,B,A | 0.070 | 2.49 | B2 | 31.026 | 30.876 | 30.612 | 28.466 | 2.764 | 2.573 | 5.899 | 7.204 | 11.141 | 7.168 | 8.980 | 14.431 | 0.079 | 0.124 | 0.241 |
| 10 | A,B,A2,A2,B,A | 0.070 | 2.49 | A21 | 31.475 | 31.274 | 31.213 | 28.611 | 2.797 | 2.585 | 5.851 | 7.114 | 11.107 | 7.313 | 9.001 | 13.811 | 0.081 | 0.125 | 0.242 |
| 10 | A,B,A2,A2,B,A | 0.070 | 2.49 | A22 | 30.841 | 31.761 | 31.755 | 30.332 | 3.215 | 2.906 | 5.914 | 7.228 | 11.433 | 7.467 | 8.921 | 13.658 | 0.079 | 0.125 | 0.244 |
| 11 | B,A,A2,A2,A,B | 0.066 | 2.87 | A1 | 31.154 | 31.066 | 32.183 | 28.555 | 2.904 | 2.628 | 5.807 | 7.084 | 11.241 | 7.060 | 9.003 | 13.867 | 0.079 | 0.126 | 0.247 |
| 11 | B,A,A2,A2,A,B | 0.066 | 2.87 | A2 | 30.445 | 31.322 | 31.133 | 28.740 | 2.949 | 2.491 | 6.118 | 7.002 | 11.014 | 7.305 | 9.003 | 13.719 | 0.079 | 0.126 | 0.243 |
| 11 | B,A,A2,A2,A,B | 0.066 | 2.87 | B1 | 30.022 | 30.852 | 30.196 | 28.675 | 2.965 | 2.474 | 5.904 | 7.094 | 11.459 | 7.253 | 8.829 | 13.707 | 0.077 | 0.126 | 0.246 |
| 11 | B,A,A2,A2,A,B | 0.066 | 2.87 | B2 | 30.966 | 31.142 | 31.656 | 29.109 | 3.124 | 2.581 | 6.130 | 7.243 | 11.042 | 7.327 | 8.878 | 13.699 | 0.083 | 0.129 | 0.245 |
| 11 | B,A,A2,A2,A,B | 0.066 | 2.87 | A21 | 29.875 | 30.066 | 30.262 | 28.554 | 2.778 | 2.365 | 6.022 | 7.099 | 11.069 | 7.289 | 9.165 | 13.436 | 0.081 | 0.128 | 0.244 |
| 11 | B,A,A2,A2,A,B | 0.066 | 2.87 | A22 | 29.803 | 30.305 | 31.737 | 28.116 | 3.235 | 2.488 | 5.903 | 7.181 | 11.041 | 7.214 | 8.998 | 13.588 | 0.082 | 0.128 | 0.242 |
| 12 | A2,A,B,B,A,A2 | 0.067 | 3.06 | A1 | 30.578 | 31.483 | 30.309 | 29.175 | 2.926 | 2.889 | 5.903 | 7.062 | 11.150 | 7.123 | 9.039 | 13.693 | 0.077 | 0.130 | 0.245 |
| 12 | A2,A,B,B,A,A2 | 0.067 | 3.06 | A2 | 30.888 | 30.734 | 30.676 | 30.434 | 2.954 | 2.889 | 5.901 | 7.002 | 11.038 | 7.344 | 8.882 | 13.686 | 0.081 | 0.127 | 0.243 |
| 12 | A2,A,B,B,A,A2 | 0.067 | 3.06 | B1 | 30.804 | 31.883 | 30.515 | 28.648 | 2.960 | 2.576 | 5.601 | 7.440 | 11.221 | 6.616 | 9.186 | 13.916 | 0.078 | 0.124 | 0.242 |
| 12 | A2,A,B,B,A,A2 | 0.067 | 3.06 | B2 | 30.094 | 29.633 | 29.766 | 28.583 | 2.714 | 2.427 | 5.917 | 7.243 | 10.947 | 7.066 | 9.060 | 13.573 | 0.079 | 0.129 | 0.243 |
| 12 | A2,A,B,B,A,A2 | 0.067 | 3.06 | A21 | 31.608 | 31.680 | 32.052 | 30.039 | 3.212 | 2.836 | 6.100 | 7.358 | 11.374 | 7.619 | 9.100 | 14.202 | 0.080 | 0.127 | 0.246 |
| 12 | A2,A,B,B,A,A2 | 0.067 | 3.06 | A22 | 31.199 | 31.550 | 32.162 | 29.349 | 3.290 | 2.507 | 5.752 | 7.133 | 11.133 | 6.985 | 8.927 | 13.563 | 0.079 | 0.126 | 0.243 |
| 13 | A2,B,A,A,B,A2 | 0.069 | 3.06 | A1 | 30.517 | 30.617 | 30.546 | 28.573 | 2.878 | 2.510 | 5.660 | 7.151 | 11.091 | 6.891 | 9.291 | 13.970 | 0.080 | 0.126 | 0.244 |
| 13 | A2,B,A,A,B,A2 | 0.069 | 3.06 | A2 | 31.517 | 30.623 | 30.888 | 28.677 | 2.715 | 2.671 | 5.849 | 7.200 | 11.007 | 7.188 | 8.849 | 13.660 | 0.078 | 0.128 | 0.242 |
| 13 | A2,B,A,A,B,A2 | 0.069 | 3.06 | B1 | 31.300 | 31.452 | 30.944 | 29.706 | 2.718 | 2.732 | 5.982 | 7.296 | 11.078 | 7.242 | 9.127 | 13.916 | 0.075 | 0.127 | 0.241 |
| 13 | A2,B,A,A,B,A2 | 0.069 | 3.06 | B2 | 31.828 | 31.474 | 31.557 | 29.428 | 2.981 | 2.569 | 5.915 | 6.977 | 11.198 | 7.243 | 8.867 | 13.661 | 0.078 | 0.125 | 0.242 |
| 13 | A2,B,A,A,B,A2 | 0.069 | 3.06 | A21 | 31.390 | 32.264 | 32.384 | 29.534 | 3.267 | 2.903 | 5.907 | 7.025 | 11.443 | 7.461 | 8.890 | 13.597 | 0.082 | 0.127 | 0.247 |
| 13 | A2,B,A,A,B,A2 | 0.069 | 3.06 | A22 | 31.062 | 31.065 | 31.010 | 28.884 | 3.079 | 2.652 | 6.012 | 7.337 | 11.002 | 7.341 | 9.069 | 13.765 | 0.079 | 0.128 | 0.244 |
| 14 | A,A2,B,B,A2,A | 0.082 | 2.32 | A1 | 31.282 | 31.268 | 31.333 | 28.502 | 3.005 | 2.553 | 6.016 | 7.078 | 11.051 | 7.001 | 9.046 | 14.107 | 0.082 | 0.127 | 0.242 |
| 14 | A,A2,B,B,A2,A | 0.082 | 2.32 | A2 | 30.267 | 31.263 | 30.804 | 29.486 | 2.860 | 2.691 | 5.819 | 7.190 | 11.014 | 7.209 | 9.165 | 14.073 | 0.080 | 0.128 | 0.242 |
| 14 | A,A2,B,B,A2,A | 0.082 | 2.32 | B1 | 31.639 | 32.152 | 31.515 | 28.417 | 2.894 | 2.485 | 6.113 | 7.203 | 10.817 | 7.415 | 9.305 | 13.272 | 0.079 | 0.125 | 0.241 |
| 14 | A,A2,B,B,A2,A | 0.082 | 2.32 | B2 | 31.239 | 31.794 | 31.628 | 30.144 | 3.141 | 2.571 | 5.982 | 7.268 | 10.953 | 7.353 | 9.139 | 13.823 | 0.081 | 0.127 | 0.240 |
| 14 | A,A2,B,B,A2,A | 0.082 | 2.32 | A21 | 30.874 | 31.641 | 32.014 | 29.185 | 3.164 | 2.588 | 6.013 | 7.080 | 11.014 | 7.068 | 9.007 | 13.651 | 0.080 | 0.128 | 0.241 |
| 14 | A,A2,B,B,A2,A | 0.082 | 2.32 | A22 | 30.337 | 31.164 | 31.357 | 30.023 | 2.912 | 2.630 | 5.857 | 6.974 | 10.999 | 6.915 | 8.971 | 13.790 | 0.079 | 0.126 | 0.245 |
| 15 | B,A2,A,A,A2,B | 0.082 | 3.06 | A1 | 30.541 | 31.251 | 30.624 | 28.741 | 2.893 | 2.957 | 5.996 | 7.185 | 11.486 | 7.175 | 9.134 | 13.944 | 0.080 | 0.126 | 0.251 |
| 15 | B,A2,A,A,A2,B | 0.082 | 3.06 | A2 | 29.760 | 30.954 | 31.293 | 28.973 | 2.986 | 2.662 | 5.784 | 7.071 | 11.239 | 6.985 | 9.041 | 13.878 | 0.079 | 0.129 | 0.245 |
| 15 | B,A2,A,A,A2,B | 0.082 | 3.06 | B1 | 31.595 | 32.412 | 32.189 | 29.526 | 2.964 | 2.732 | 5.673 | 7.313 | 11.415 | 7.214 | 9.283 | 13.817 | 0.078 | 0.126 | 0.244 |
| 15 | B,A2,A,A,A2,B | 0.082 | 3.06 | B2 | 31.691 | 32.298 | 30.926 | 28.424 | 2.942 | 2.538 | 6.119 | 7.039 | 10.980 | 7.312 | 8.903 | 13.653 | 0.079 | 0.127 | 0.242 |
| 15 | B,A2,A,A,A2,B | 0.082 | 3.06 | A21 | 30.868 | 30.738 | 29.848 | 28.947 | 2.830 | 2.659 | 5.920 | 7.244 | 11.271 | 7.326 | 9.012 | 13.995 | 0.079 | 0.127 | 0.244 |
| 15 | B,A2,A,A,A2,B | 0.082 | 3.06 | A22 | 31.276 | 31.396 | 31.419 | 29.408 | 2.766 | 2.764 | 5.959 | 7.337 | 11.428 | 7.495 | 8.965 | 13.896 | 0.082 | 0.126 | 0.246 |
| 16 | A,B,A2,A2,B,A | 0.087 | 3.06 | A1 | 31.456 | 31.437 | 31.733 | 29.682 | 2.992 | 2.602 | 5.817 | 7.173 | 11.062 | 7.316 | 8.882 | 13.446 | 0.078 | 0.127 | 0.244 |
| 16 | A,B,A2,A2,B,A | 0.087 | 3.06 | A2 | 31.002 | 32.219 | 31.716 | 29.695 | 3.318 | 2.686 | 5.889 | 7.052 | 10.794 | 7.220 | 8.845 | 13.306 | 0.081 | 0.125 | 0.244 |
| 16 | A,B,A2,A2,B,A | 0.087 | 3.06 | B1 | 30.788 | 30.869 | 30.911 | 29.241 | 2.906 | 2.729 | 5.946 | 6.958 | 11.044 | 7.403 | 8.802 | 13.761 | 0.079 | 0.126 | 0.242 |
| 16 | A,B,A2,A2,B,A | 0.087 | 3.06 | B2 | 30.563 | 31.072 | 30.319 | 28.802 | 2.753 | 2.762 | 5.976 | 7.162 | 10.864 | 7.280 | 9.114 | 13.416 | 0.079 | 0.124 | 0.240 |
| 16 | A,B,A2,A2,B,A | 0.087 | 3.06 | A21 | 29.918 | 30.003 | 30.638 | 28.673 | 2.857 | 2.393 | 5.831 | 7.044 | 10.947 | 7.367 | 9.064 | 13.805 | 0.081 | 0.126 | 0.242 |
| 16 | A,B,A2,A2,B,A | 0.087 | 3.06 | A22 | 31.323 | 32.003 | 32.637 | 28.654 | 3.281 | 2.665 | 5.761 | 7.174 | 11.248 | 7.076 | 9.124 | 14.001 | 0.077 | 0.128 | 0.241 |
| 17 | B,A,A2,A2,A,B | 0.095 | 2.90 | A1 | 31.244 | 31.218 | 31.375 | 29.401 | 2.781 | 2.349 | 5.769 | 6.948 | 11.171 | 7.228 | 8.865 | 13.575 | 0.079 | 0.126 | 0.245 |
| 17 | B,A,A2,A2,A,B | 0.095 | 2.90 | A2 | 31.023 | 30.817 | 31.771 | 29.089 | 2.823 | 2.593 | 5.807 | 7.106 | 11.339 | 7.282 | 9.072 | 13.621 | 0.079 | 0.126 | 0.246 |
| 17 | B,A,A2,A2,A,B | 0.095 | 2.90 | B1 | 31.799 | 31.479 | 31.446 | 28.416 | 2.928 | 2.543 | 5.866 | 7.156 | 10.952 | 7.048 | 8.937 | 13.870 | 0.082 | 0.128 | 0.243 |
| 17 | B,A,A2,A2,A,B | 0.095 | 2.90 | B2 | 31.227 | 30.799 | 30.514 | 28.779 | 2.919 | 2.590 | 5.846 | 6.986 | 11.343 | 6.893 | 8.855 | 13.881 | 0.076 | 0.125 | 0.244 |
| 17 | B,A,A2,A2,A,B | 0.095 | 2.90 | A21 | 31.312 | 31.439 | 32.435 | 31.436 | 3.237 | 2.689 | 5.869 | 7.161 | 11.094 | 7.328 | 8.995 | 13.584 | 0.078 | 0.130 | 0.244 |
| 17 | B,A,A2,A2,A,B | 0.095 | 2.90 | A22 | 31.331 | 32.330 | 30.801 | 29.069 | 2.817 | 2.614 | 6.014 | 7.398 | 10.893 | 7.306 | 9.181 | 13.676 | 0.078 | 0.128 | 0.244 |
| 18 | A2,A,B,B,A,A2 | 0.088 | 2.70 | A1 | 31.503 | 31.500 | 30.820 | 29.266 | 2.617 | 2.588 | 5.986 | 7.138 | 11.362 | 7.214 | 9.488 | 14.010 | 0.077 | 0.129 | 0.244 |
| 18 | A2,A,B,B,A,A2 | 0.088 | 2.70 | A2 | 31.515 | 31.674 | 31.498 | 28.971 | 2.848 | 2.578 | 5.908 | 7.004 | 10.813 | 7.215 | 9.002 | 13.619 | 0.082 | 0.127 | 0.245 |
| 18 | A2,A,B,B,A,A2 | 0.088 | 2.70 | B1 | 31.534 | 30.939 | 31.105 | 30.336 | 2.790 | 2.787 | 5.834 | 7.180 | 10.924 | 7.214 | 9.019 | 13.483 | 0.078 | 0.126 | 0.242 |
| 18 | A2,A,B,B,A,A2 | 0.088 | 2.70 | B2 | 30.310 | 31.130 | 30.670 | 29.292 | 3.018 | 2.829 | 6.104 | 7.139 | 11.391 | 7.402 | 9.199 | 14.226 | 0.080 | 0.126 | 0.242 |
| 18 | A2,A,B,B,A,A2 | 0.088 | 2.70 | A21 | 30.526 | 31.624 | 31.488 | 28.475 | 3.066 | 2.562 | 5.900 | 6.954 | 11.431 | 7.239 | 8.852 | 14.104 | 0.081 | 0.127 | 0.249 |
| 18 | A2,A,B,B,A,A2 | 0.088 | 2.70 | A22 | 31.097 | 31.297 | 31.490 | 29.666 | 2.775 | 2.668 | 5.915 | 7.048 | 11.016 | 7.353 | 8.865 | 13.696 | 0.078 | 0.126 | 0.242 |
| 19 | A2,B,A,A,B,A2 | 0.100 | 2.70 | A1 | 30.899 | 31.419 | 31.645 | 29.530 | 3.167 | 2.728 | 5.966 | 7.187 | 10.997 | 7.441 | 8.899 | 13.618 | 0.081 | 0.125 | 0.243 |
| 19 | A2,B,A,A,B,A2 | 0.100 | 2.70 | A2 | 31.360 | 31.960 | 31.973 | 29.698 | 2.848 | 2.535 | 6.062 | 7.250 | 11.139 | 7.359 | 8.989 | 13.517 | 0.081 | 0.127 | 0.247 |
| 19 | A2,B,A,A,B,A2 | 0.100 | 2.70 | B1 | 30.931 | 30.796 | 31.684 | 29.023 | 3.139 | 2.648 | 6.064 | 7.276 | 11.139 | 7.307 | 8.956 | 13.562 | 0.077 | 0.125 | 0.242 |
| 19 | A2,B,A,A,B,A2 | 0.100 | 2.70 | B2 | 30.959 | 31.655 | 31.955 | 29.839 | 3.173 | 2.528 | 5.963 | 6.981 | 11.294 | 7.245 | 8.927 | 13.949 | 0.079 | 0.125 | 0.242 |
| 19 | A2,B,A,A,B,A2 | 0.100 | 2.70 | A21 | 31.644 | 31.485 | 31.005 | 29.886 | 2.786 | 2.698 | 5.801 | 7.062 | 10.819 | 7.040 | 8.897 | 13.446 | 0.079 | 0.127 | 0.241 |
| 19 | A2,B,A,A,B,A2 | 0.100 | 2.70 | A22 | 31.415 | 31.663 | 31.684 | 28.541 | 3.191 | 2.745 | 5.925 | 7.179 | 10.899 | 7.388 | 9.213 | 13.537 | 0.079 | 0.127 | 0.242 |
| 20 | A,A2,B,B,A2,A | 0.097 | 2.61 | A1 | 30.860 | 31.119 | 31.878 | 29.114 | 3.094 | 2.725 | 6.002 | 6.995 | 11.369 | 7.502 | 8.941 | 13.827 | 0.081 | 0.128 | 0.247 |
| 20 | A,A2,B,B,A2,A | 0.097 | 2.61 | A2 | 30.513 | 31.437 | 29.944 | 29.880 | 2.751 | 2.597 | 5.853 | 7.093 | 11.323 | 7.059 | 9.125 | 14.072 | 0.082 | 0.127 | 0.245 |
| 20 | A,A2,B,B,A2,A | 0.097 | 2.61 | B1 | 31.425 | 31.143 | 31.979 | 29.765 | 2.878 | 2.685 | 5.940 | 6.931 | 10.919 | 7.008 | 9.011 | 13.409 | 0.078 | 0.125 | 0.242 |
| 20 | A,A2,B,B,A2,A | 0.097 | 2.61 | B2 | 32.003 | 31.529 | 32.028 | 28.242 | 2.952 | 2.441 | 5.990 | 7.047 | 10.857 | 7.322 | 8.931 | 13.652 | 0.081 | 0.128 | 0.243 |
| 20 | A,A2,B,B,A2,A | 0.097 | 2.61 | A21 | 30.159 | 30.683 | 30.738 | 28.912 | 2.957 | 2.585 | 5.822 | 6.903 | 10.939 | 7.215 | 8.930 | 13.733 | 0.079 | 0.125 | 0.242 |
| 20 | A,A2,B,B,A2,A | 0.097 | 2.61 | A22 | 30.748 | 30.627 | 30.875 | 28.433 | 2.763 | 2.469 | 5.998 | 7.087 | 11.074 | 7.287 | 9.007 | 13.744 | 0.079 | 0.127 | 0.242 |
| 21 | B,A2,A,A,A2,B | 0.097 | 2.47 | A1 | 30.664 | 31.705 | 30.913 | 29.353 | 2.944 | 2.598 | 5.773 | 7.186 | 10.965 | 7.314 | 9.118 | 13.642 | 0.081 | 0.127 | 0.241 |
| 21 | B,A2,A,A,A2,B | 0.097 | 2.47 | A2 | 31.044 | 31.820 | 32.335 | 29.207 | 3.165 | 2.684 | 6.081 | 7.051 | 10.921 | 7.467 | 8.905 | 13.775 | 0.080 | 0.129 | 0.244 |
| 21 | B,A2,A,A,A2,B | 0.097 | 2.47 | B1 | 31.166 | 31.380 | 31.682 | 28.585 | 3.050 | 2.556 | 6.025 | 7.273 | 11.136 | 7.342 | 9.030 | 13.873 | 0.076 | 0.125 | 0.242 |
| 21 | B,A2,A,A,A2,B | 0.097 | 2.47 | B2 | 30.269 | 30.972 | 30.960 | 28.417 | 2.886 | 2.431 | 5.854 | 7.151 | 10.983 | 7.468 | 8.872 | 13.379 | 0.078 | 0.126 | 0.240 |
| 21 | B,A2,A,A,A2,B | 0.097 | 2.47 | A21 | 31.989 | 31.155 | 31.833 | 29.224 | 3.039 | 2.466 | 5.731 | 7.308 | 11.039 | 7.292 | 9.051 | 13.673 | 0.078 | 0.126 | 0.245 |
| 21 | B,A2,A,A,A2,B | 0.097 | 2.47 | A22 | 30.589 | 31.236 | 31.202 | 29.197 | 3.019 | 2.669 | 5.973 | 7.119 | 10.937 | 7.359 | 8.889 | 13.703 | 0.079 | 0.128 | 0.245 |
| 22 | A,B,A2,A2,B,A | 0.103 | 2.83 | A1 | 30.283 | 31.125 | 30.796 | 28.484 | 3.003 | 2.512 | 5.882 | 6.911 | 11.029 | 7.298 | 8.923 | 13.642 | 0.081 | 0.126 | 0.242 |
| 22 | A,B,A2,A2,B,A | 0.103 | 2.83 | A2 | 30.841 | 31.525 | 31.307 | 28.326 | 2.978 | 2.333 | 5.840 | 6.947 | 11.057 | 7.274 | 8.883 | 13.573 | 0.079 | 0.128 | 0.244 |
| 22 | A,B,A2,A2,B,A | 0.103 | 2.83 | B1 | 31.364 | 31.146 | 31.943 | 29.893 | 2.844 | 2.707 | 5.839 | 7.025 | 11.193 | 7.185 | 8.848 | 13.696 | 0.077 | 0.127 | 0.248 |
| 22 | A,B,A2,A2,B,A | 0.103 | 2.83 | B2 | 30.212 | 31.154 | 31.807 | 28.275 | 2.753 | 2.551 | 5.911 | 7.091 | 10.922 | 7.274 | 8.923 | 13.732 | 0.078 | 0.124 | 0.243 |
| 22 | A,B,A2,A2,B,A | 0.103 | 2.83 | A21 | 31.757 | 31.277 | 32.511 | 29.431 | 3.273 | 2.532 | 6.056 | 6.991 | 11.060 | 7.653 | 9.117 | 13.726 | 0.083 | 0.126 | 0.243 |
| 22 | A,B,A2,A2,B,A | 0.103 | 2.83 | A22 | 31.122 | 31.202 | 31.187 | 29.288 | 2.614 | 2.704 | 5.727 | 7.188 | 11.165 | 7.286 | 8.996 | 13.843 | 0.079 | 0.131 | 0.247 |
| 23 | B,A,A2,A2,A,B | 0.100 | 2.83 | A1 | 30.660 | 31.521 | 31.353 | 29.114 | 2.942 | 2.566 | 5.927 | 7.027 | 10.924 | 7.268 | 9.020 | 13.478 | 0.080 | 0.127 | 0.244 |
| 23 | B,A,A2,A2,A,B | 0.100 | 2.83 | A2 | 30.447 | 30.974 | 30.808 | 28.630 | 2.964 | 2.578 | 6.085 | 7.088 | 10.888 | 7.292 | 8.895 | 13.512 | 0.081 | 0.129 | 0.247 |
| 23 | B,A,A2,A2,A,B | 0.100 | 2.83 | B1 | 30.731 | 30.580 | 30.732 | 27.986 | 2.980 | 2.450 | 5.995 | 7.418 | 11.094 | 7.231 | 9.175 | 13.562 | 0.076 | 0.124 | 0.244 |
| 23 | B,A,A2,A2,A,B | 0.100 | 2.83 | B2 | 31.664 | 31.597 | 31.529 | 29.313 | 2.982 | 2.688 | 5.764 | 7.095 | 10.941 | 7.127 | 9.029 | 13.480 | 0.079 | 0.124 | 0.240 |
| 23 | B,A,A2,A2,A,B | 0.100 | 2.83 | A21 | 31.295 | 31.143 | 31.223 | 29.734 | 2.972 | 2.613 | 5.885 | 7.022 | 11.133 | 7.042 | 8.890 | 13.634 | 0.079 | 0.128 | 0.243 |
| 23 | B,A,A2,A2,A,B | 0.100 | 2.83 | A22 | 31.174 | 30.818 | 31.322 | 28.912 | 3.007 | 2.648 | 5.990 | 7.020 | 11.136 | 7.170 | 8.938 | 13.834 | 0.079 | 0.128 | 0.245 |

## Số thô đo lại `Auto` (`pathb9-measure-auto-1`, `parse.py --rows`)

### Số thô (ms) từng lần chạy

| vòng | thứ tự | tải_ngoài | loadavg | lần | render:Off | render:Counters | render:Timings | render:GpuTimings | encode:Timings | encode:GpuTimings | vp:render:M0 | vp:render:M4 | vp:render:M15 | vp:render95:M0 | vp:render95:M4 | vp:render95:M15 | vp:encode:M0 | vp:encode:M4 | vp:encode:M15 |
|---|---|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 | A2,A,B,B,A,A2 | 0.083 | 1.89 | A1 | 30.469 | 30.941 | 30.585 | 29.503 | 2.829 | 2.568 | 6.181 | 7.176 | 11.122 | 7.611 | 8.979 | 13.750 | 0.082 | 0.130 | 0.245 |
| 0 | A2,A,B,B,A,A2 | 0.083 | 1.89 | A2 | 30.167 | 30.244 | 30.728 | 30.121 | 2.962 | 2.756 | 5.982 | 7.054 | 11.164 | 7.291 | 8.983 | 14.113 | 0.079 | 0.128 | 0.246 |
| 0 | A2,A,B,B,A,A2 | 0.083 | 1.89 | B1 | 31.442 | 31.527 | 31.072 | 29.044 | 2.920 | 2.609 | 5.817 | 7.122 | 11.055 | 7.011 | 9.127 | 13.741 | 0.079 | 0.125 | 0.242 |
| 0 | A2,A,B,B,A,A2 | 0.083 | 1.89 | B2 | 31.089 | 32.493 | 31.684 | 28.758 | 3.175 | 2.646 | 5.868 | 7.426 | 11.244 | 7.166 | 9.147 | 13.837 | 0.077 | 0.125 | 0.240 |
| 0 | A2,A,B,B,A,A2 | 0.083 | 1.89 | A21 | 30.610 | 31.737 | 31.562 | 29.101 | 2.844 | 2.669 | 5.818 | 7.096 | 11.035 | 7.203 | 8.923 | 13.748 | 0.076 | 0.127 | 0.243 |
| 0 | A2,A,B,B,A,A2 | 0.083 | 1.89 | A22 | 30.764 | 32.513 | 31.344 | 28.622 | 3.317 | 2.858 | 6.135 | 7.295 | 10.923 | 7.447 | 9.193 | 13.600 | 0.082 | 0.129 | 0.247 |
| 1 | A2,B,A,A,B,A2 | 0.083 | 2.82 | A1 | 30.501 | 30.868 | 32.168 | 29.534 | 3.229 | 2.681 | 6.020 | 7.032 | 10.859 | 7.445 | 9.011 | 13.550 | 0.077 | 0.128 | 0.243 |
| 1 | A2,B,A,A,B,A2 | 0.083 | 2.82 | A2 | 30.381 | 30.741 | 31.759 | 28.827 | 3.230 | 2.720 | 5.966 | 7.447 | 11.121 | 7.235 | 8.894 | 13.613 | 0.079 | 0.127 | 0.247 |
| 1 | A2,B,A,A,B,A2 | 0.083 | 2.82 | B1 | 30.801 | 31.021 | 31.334 | 28.558 | 2.820 | 2.539 | 5.715 | 7.226 | 11.046 | 7.073 | 9.265 | 13.861 | 0.080 | 0.127 | 0.244 |
| 1 | A2,B,A,A,B,A2 | 0.083 | 2.82 | B2 | 30.455 | 30.898 | 31.554 | 29.606 | 2.956 | 2.876 | 5.795 | 7.126 | 11.043 | 7.134 | 9.124 | 13.602 | 0.078 | 0.128 | 0.245 |
| 1 | A2,B,A,A,B,A2 | 0.083 | 2.82 | A21 | 31.161 | 31.766 | 31.773 | 29.884 | 2.918 | 2.758 | 5.855 | 7.134 | 11.613 | 7.159 | 8.928 | 13.814 | 0.082 | 0.128 | 0.248 |
| 1 | A2,B,A,A,B,A2 | 0.083 | 2.82 | A22 | 31.082 | 31.924 | 31.703 | 28.236 | 3.016 | 2.401 | 5.847 | 7.253 | 11.046 | 7.279 | 9.070 | 13.607 | 0.079 | 0.127 | 0.244 |
| 2 | A,A2,B,B,A2,A | 0.079 | 2.82 | A1 | 30.967 | 31.893 | 31.227 | 29.718 | 3.049 | 2.845 | 5.763 | 7.082 | 10.988 | 7.066 | 8.807 | 13.516 | 0.079 | 0.129 | 0.250 |
| 2 | A,A2,B,B,A2,A | 0.079 | 2.82 | A2 | 32.163 | 31.143 | 32.046 | 29.398 | 3.007 | 2.685 | 6.153 | 6.941 | 10.993 | 7.428 | 8.836 | 13.491 | 0.081 | 0.126 | 0.244 |
| 2 | A,A2,B,B,A2,A | 0.079 | 2.82 | B1 | 30.637 | 31.804 | 31.160 | 29.985 | 3.003 | 2.773 | 6.126 | 7.361 | 11.524 | 7.358 | 9.080 | 13.754 | 0.077 | 0.126 | 0.240 |
| 2 | A,A2,B,B,A2,A | 0.079 | 2.82 | B2 | 30.639 | 31.822 | 31.501 | 29.140 | 2.826 | 2.577 | 5.789 | 6.833 | 11.195 | 7.420 | 8.839 | 13.826 | 0.078 | 0.125 | 0.242 |
| 2 | A,A2,B,B,A2,A | 0.079 | 2.82 | A21 | 31.379 | 32.181 | 30.670 | 29.155 | 2.745 | 2.614 | 6.044 | 7.023 | 11.166 | 7.491 | 8.904 | 13.308 | 0.082 | 0.128 | 0.244 |
| 2 | A,A2,B,B,A2,A | 0.079 | 2.82 | A22 | 30.322 | 31.055 | 30.552 | 28.821 | 2.868 | 2.620 | 5.936 | 7.216 | 10.787 | 7.267 | 9.035 | 13.856 | 0.081 | 0.127 | 0.243 |
| 3 | B,A2,A,A,A2,B | 0.086 | 2.94 | A1 | 30.728 | 31.076 | 31.551 | 28.946 | 2.828 | 2.767 | 5.908 | 6.837 | 11.122 | 7.274 | 8.727 | 13.624 | 0.078 | 0.127 | 0.243 |
| 3 | B,A2,A,A,A2,B | 0.086 | 2.94 | A2 | 30.609 | 31.307 | 30.275 | 29.444 | 2.808 | 2.785 | 6.068 | 7.153 | 11.441 | 7.293 | 9.036 | 13.976 | 0.081 | 0.126 | 0.244 |
| 3 | B,A2,A,A,A2,B | 0.086 | 2.94 | B1 | 31.523 | 31.488 | 31.208 | 29.141 | 2.906 | 2.554 | 6.130 | 7.164 | 10.966 | 7.426 | 9.130 | 13.500 | 0.079 | 0.127 | 0.244 |
| 3 | B,A2,A,A,A2,B | 0.086 | 2.94 | B2 | 31.241 | 31.231 | 31.009 | 28.693 | 2.915 | 2.586 | 5.875 | 7.054 | 10.899 | 7.252 | 9.131 | 13.634 | 0.076 | 0.126 | 0.240 |
| 3 | B,A2,A,A,A2,B | 0.086 | 2.94 | A21 | 31.142 | 31.540 | 31.207 | 28.591 | 3.003 | 2.605 | 5.904 | 6.984 | 10.865 | 7.283 | 8.915 | 13.255 | 0.081 | 0.128 | 0.243 |
| 3 | B,A2,A,A,A2,B | 0.086 | 2.94 | A22 | 30.828 | 31.874 | 31.558 | 29.134 | 2.654 | 2.645 | 5.903 | 6.878 | 11.144 | 7.335 | 8.927 | 13.911 | 0.080 | 0.127 | 0.247 |
| 4 | A,B,A2,A2,B,A | 0.079 | 2.94 | A1 | 31.262 | 31.139 | 31.415 | 29.933 | 3.106 | 2.620 | 6.003 | 6.939 | 11.059 | 7.289 | 8.906 | 13.500 | 0.079 | 0.125 | 0.247 |
| 4 | A,B,A2,A2,B,A | 0.079 | 2.94 | A2 | 30.550 | 31.431 | 30.858 | 29.284 | 2.871 | 2.562 | 6.158 | 7.172 | 11.232 | 7.485 | 9.044 | 13.804 | 0.081 | 0.127 | 0.243 |
| 4 | A,B,A2,A2,B,A | 0.079 | 2.94 | B1 | 36.004 | 36.125 | 37.286 | 33.706 | 3.398 | 3.028 | 5.823 | 7.072 | 11.205 | 7.227 | 9.057 | 13.749 | 0.076 | 0.124 | 0.241 |
| 4 | A,B,A2,A2,B,A | 0.079 | 2.94 | B2 | 30.864 | 31.505 | 31.020 | 29.863 | 2.663 | 2.719 | 5.871 | 7.285 | 10.997 | 7.241 | 9.156 | 13.726 | 0.079 | 0.130 | 0.244 |
| 4 | A,B,A2,A2,B,A | 0.079 | 2.94 | A21 | 31.172 | 30.849 | 31.723 | 28.485 | 2.982 | 2.530 | 5.943 | 7.076 | 10.934 | 7.336 | 8.971 | 13.763 | 0.081 | 0.128 | 0.245 |
| 4 | A,B,A2,A2,B,A | 0.079 | 2.94 | A22 | 31.049 | 31.465 | 31.892 | 28.335 | 3.045 | 2.574 | 5.880 | 7.151 | 11.002 | 7.233 | 8.972 | 13.926 | 0.078 | 0.128 | 0.242 |
| 5 | B,A,A2,A2,A,B | 0.086 | 2.60 | A1 | 30.349 | 31.459 | 31.331 | 29.265 | 2.838 | 2.747 | 5.731 | 7.214 | 10.829 | 6.843 | 8.984 | 13.571 | 0.079 | 0.129 | 0.244 |
| 5 | B,A,A2,A2,A,B | 0.086 | 2.60 | A2 | 30.518 | 32.034 | 30.371 | 28.615 | 2.785 | 2.551 | 5.901 | 7.123 | 10.983 | 7.222 | 8.978 | 13.927 | 0.079 | 0.128 | 0.248 |
| 5 | B,A,A2,A2,A,B | 0.086 | 2.60 | B1 | 31.123 | 31.197 | 32.247 | 29.359 | 2.932 | 2.691 | 5.863 | 6.969 | 11.196 | 7.165 | 8.917 | 13.972 | 0.077 | 0.125 | 0.240 |
| 5 | B,A,A2,A2,A,B | 0.086 | 2.60 | B2 | 30.987 | 32.109 | 30.717 | 29.032 | 2.804 | 2.546 | 5.899 | 6.908 | 11.323 | 7.078 | 8.904 | 13.666 | 0.077 | 0.124 | 0.244 |
| 5 | B,A,A2,A2,A,B | 0.086 | 2.60 | A21 | 31.340 | 31.212 | 31.364 | 29.281 | 2.840 | 2.645 | 5.780 | 7.023 | 10.926 | 6.822 | 8.951 | 13.543 | 0.080 | 0.125 | 0.244 |
| 5 | B,A,A2,A2,A,B | 0.086 | 2.60 | A22 | 30.835 | 30.832 | 31.705 | 29.615 | 2.974 | 2.500 | 5.967 | 7.175 | 11.235 | 7.326 | 9.221 | 13.595 | 0.081 | 0.128 | 0.242 |
| 6 | A2,A,B,B,A,A2 | 0.078 | 2.60 | A1 | 31.440 | 31.350 | 31.858 | 28.817 | 3.256 | 2.798 | 5.992 | 6.930 | 11.395 | 7.199 | 8.947 | 13.604 | 0.078 | 0.127 | 0.246 |
| 6 | A2,A,B,B,A,A2 | 0.078 | 2.60 | A2 | 30.563 | 30.969 | 31.815 | 28.491 | 2.946 | 2.477 | 5.800 | 7.166 | 11.503 | 6.894 | 9.141 | 13.797 | 0.077 | 0.126 | 0.245 |
| 6 | A2,A,B,B,A,A2 | 0.078 | 2.60 | B1 | 31.665 | 32.119 | 31.573 | 30.450 | 3.141 | 2.521 | 6.043 | 7.223 | 11.046 | 7.435 | 8.995 | 13.647 | 0.078 | 0.124 | 0.240 |
| 6 | A2,A,B,B,A,A2 | 0.078 | 2.60 | B2 | 30.574 | 30.963 | 31.143 | 29.047 | 2.945 | 2.560 | 5.846 | 7.092 | 10.976 | 7.144 | 8.930 | 13.758 | 0.076 | 0.128 | 0.247 |
| 6 | A2,A,B,B,A,A2 | 0.078 | 2.60 | A21 | 30.470 | 31.341 | 31.096 | 28.747 | 2.982 | 2.608 | 5.924 | 7.264 | 10.962 | 7.453 | 9.060 | 13.602 | 0.080 | 0.130 | 0.246 |
| 6 | A2,A,B,B,A,A2 | 0.078 | 2.60 | A22 | 31.556 | 31.189 | 31.387 | 30.128 | 2.975 | 2.765 | 5.956 | 7.226 | 11.154 | 7.234 | 8.964 | 13.957 | 0.081 | 0.130 | 0.246 |
| 7 | A2,B,A,A,B,A2 | 0.101 | 2.80 | A1 | 30.610 | 31.631 | 31.324 | 29.725 | 2.980 | 2.802 | 5.824 | 7.353 | 11.021 | 7.130 | 9.353 | 13.648 | 0.080 | 0.130 | 0.243 |
| 7 | A2,B,A,A,B,A2 | 0.101 | 2.80 | A2 | 31.490 | 31.479 | 32.766 | 29.390 | 3.212 | 2.776 | 5.943 | 7.171 | 11.102 | 7.506 | 8.982 | 14.123 | 0.082 | 0.126 | 0.245 |
| 7 | A2,B,A,A,B,A2 | 0.101 | 2.80 | B1 | 31.094 | 30.911 | 31.310 | 28.603 | 2.778 | 2.634 | 5.741 | 7.262 | 11.365 | 7.006 | 8.863 | 13.364 | 0.075 | 0.125 | 0.244 |
| 7 | A2,B,A,A,B,A2 | 0.101 | 2.80 | B2 | 30.312 | 32.021 | 31.005 | 29.450 | 2.915 | 2.682 | 5.801 | 7.238 | 11.250 | 6.824 | 9.056 | 13.692 | 0.078 | 0.126 | 0.243 |
| 7 | A2,B,A,A,B,A2 | 0.101 | 2.80 | A21 | 31.381 | 30.925 | 31.523 | 28.777 | 3.026 | 2.663 | 5.860 | 7.069 | 11.122 | 7.207 | 8.923 | 13.786 | 0.082 | 0.126 | 0.242 |
| 7 | A2,B,A,A,B,A2 | 0.101 | 2.80 | A22 | 31.732 | 31.587 | 31.402 | 29.013 | 2.961 | 2.731 | 5.810 | 7.258 | 11.529 | 7.223 | 9.160 | 14.152 | 0.082 | 0.132 | 0.248 |
| 8 | A,A2,B,B,A2,A | 0.113 | 2.80 | A1 | 30.703 | 31.126 | 30.882 | 28.649 | 2.664 | 2.753 | 5.970 | 7.329 | 11.248 | 7.294 | 9.196 | 13.861 | 0.081 | 0.129 | 0.240 |
| 8 | A,A2,B,B,A2,A | 0.113 | 2.80 | A2 | 30.653 | 32.179 | 31.876 | 29.098 | 3.053 | 2.652 | 6.030 | 7.101 | 11.292 | 7.452 | 8.954 | 13.638 | 0.080 | 0.127 | 0.244 |
| 8 | A,A2,B,B,A2,A | 0.113 | 2.80 | B1 | 30.335 | 30.591 | 30.245 | 28.685 | 2.964 | 2.444 | 5.992 | 7.171 | 10.783 | 7.294 | 8.990 | 13.643 | 0.083 | 0.131 | 0.246 |
| 8 | A,A2,B,B,A2,A | 0.113 | 2.80 | B2 | 30.555 | 31.162 | 31.299 | 29.628 | 2.827 | 2.828 | 5.778 | 6.993 | 11.220 | 7.235 | 9.023 | 13.864 | 0.076 | 0.125 | 0.240 |
| 8 | A,A2,B,B,A2,A | 0.113 | 2.80 | A21 | 32.202 | 32.173 | 31.775 | 29.298 | 2.887 | 2.576 | 6.132 | 7.135 | 10.884 | 7.541 | 8.915 | 13.498 | 0.081 | 0.127 | 0.244 |
| 8 | A,A2,B,B,A2,A | 0.113 | 2.80 | A22 | 31.771 | 32.061 | 31.748 | 28.921 | 2.828 | 2.838 | 5.754 | 7.238 | 11.469 | 7.080 | 9.281 | 14.123 | 0.081 | 0.129 | 0.250 |
| 9 | B,A2,A,A,A2,B | 0.095 | 2.74 | A1 | 31.694 | 31.389 | 31.191 | 28.618 | 2.929 | 2.602 | 6.029 | 7.215 | 11.012 | 7.279 | 8.937 | 14.134 | 0.082 | 0.129 | 0.242 |
| 9 | B,A2,A,A,A2,B | 0.095 | 2.74 | A2 | 30.734 | 30.952 | 31.192 | 28.670 | 3.004 | 2.578 | 6.013 | 7.211 | 11.143 | 7.317 | 9.193 | 13.896 | 0.084 | 0.132 | 0.248 |
| 9 | B,A2,A,A,A2,B | 0.095 | 2.74 | B1 | 31.075 | 30.840 | 31.455 | 28.287 | 2.936 | 2.576 | 5.963 | 7.196 | 10.757 | 7.445 | 8.987 | 13.574 | 0.080 | 0.129 | 0.242 |
| 9 | B,A2,A,A,A2,B | 0.095 | 2.74 | B2 | 30.823 | 30.756 | 31.261 | 29.578 | 2.715 | 2.749 | 5.916 | 7.196 | 10.922 | 7.279 | 9.226 | 13.567 | 0.076 | 0.125 | 0.241 |
| 9 | B,A2,A,A,A2,B | 0.095 | 2.74 | A21 | 31.455 | 31.475 | 32.405 | 28.358 | 3.170 | 2.595 | 5.801 | 7.129 | 10.990 | 7.110 | 9.259 | 13.857 | 0.081 | 0.131 | 0.245 |
| 9 | B,A2,A,A,A2,B | 0.095 | 2.74 | A22 | 31.399 | 31.768 | 31.191 | 28.986 | 3.038 | 2.582 | 6.076 | 7.277 | 10.980 | 7.335 | 9.264 | 13.318 | 0.081 | 0.130 | 0.244 |
| 10 | A,B,A2,A2,B,A | 0.110 | 2.86 | A1 | 31.720 | 31.481 | 31.304 | 29.133 | 2.999 | 2.776 | 6.164 | 7.158 | 11.163 | 7.564 | 9.076 | 13.624 | 0.081 | 0.130 | 0.244 |
| 10 | A,B,A2,A2,B,A | 0.110 | 2.86 | A2 | 30.658 | 31.269 | 30.623 | 29.370 | 2.593 | 2.752 | 5.864 | 7.287 | 10.937 | 7.168 | 9.099 | 13.788 | 0.080 | 0.128 | 0.242 |
| 10 | A,B,A2,A2,B,A | 0.110 | 2.86 | B1 | 30.883 | 31.952 | 31.673 | 29.511 | 2.979 | 2.778 | 6.030 | 7.277 | 11.072 | 7.335 | 9.130 | 13.749 | 0.080 | 0.125 | 0.243 |
| 10 | A,B,A2,A2,B,A | 0.110 | 2.86 | B2 | 31.365 | 31.740 | 31.489 | 29.000 | 3.052 | 2.691 | 5.977 | 7.201 | 11.133 | 7.179 | 8.974 | 13.987 | 0.080 | 0.126 | 0.242 |
| 10 | A,B,A2,A2,B,A | 0.110 | 2.86 | A21 | 31.730 | 31.393 | 32.504 | 30.105 | 3.254 | 2.675 | 6.065 | 7.427 | 10.797 | 7.371 | 9.131 | 13.646 | 0.082 | 0.129 | 0.241 |
| 10 | A,B,A2,A2,B,A | 0.110 | 2.86 | A22 | 30.796 | 31.883 | 31.859 | 28.793 | 2.986 | 2.661 | 5.871 | 6.946 | 10.723 | 7.125 | 8.765 | 13.139 | 0.077 | 0.128 | 0.241 |
| 11 | B,A,A2,A2,A,B | 0.117 | 2.86 | A1 | 30.695 | 31.407 | 31.339 | 29.116 | 3.163 | 2.617 | 5.838 | 7.072 | 11.007 | 7.118 | 8.952 | 13.500 | 0.078 | 0.128 | 0.245 |
| 11 | B,A,A2,A2,A,B | 0.117 | 2.86 | A2 | 31.217 | 30.967 | 31.693 | 29.237 | 2.949 | 2.835 | 5.709 | 6.950 | 11.245 | 6.942 | 8.950 | 13.850 | 0.078 | 0.126 | 0.246 |
| 11 | B,A,A2,A2,A,B | 0.117 | 2.86 | B1 | 31.267 | 31.540 | 32.279 | 28.742 | 2.875 | 2.577 | 6.083 | 7.107 | 11.015 | 7.362 | 8.968 | 13.803 | 0.078 | 0.126 | 0.242 |
| 11 | B,A,A2,A2,A,B | 0.117 | 2.86 | B2 | 31.073 | 32.059 | 31.983 | 29.301 | 3.126 | 2.739 | 5.928 | 7.039 | 11.026 | 7.095 | 9.006 | 13.419 | 0.081 | 0.126 | 0.241 |
| 11 | B,A,A2,A2,A,B | 0.117 | 2.86 | A21 | 30.446 | 31.558 | 31.396 | 29.373 | 2.985 | 2.766 | 6.047 | 7.016 | 11.113 | 7.410 | 8.861 | 13.621 | 0.080 | 0.126 | 0.240 |
| 11 | B,A,A2,A2,A,B | 0.117 | 2.86 | A22 | 31.373 | 32.315 | 31.581 | 29.495 | 2.767 | 2.604 | 5.996 | 7.284 | 11.011 | 7.273 | 9.018 | 13.816 | 0.079 | 0.129 | 0.244 |
| 12 | A2,A,B,B,A,A2 | 0.117 | 2.88 | A1 | 30.466 | 31.581 | 31.766 | 28.926 | 2.998 | 2.437 | 5.765 | 7.125 | 11.047 | 7.230 | 9.199 | 13.774 | 0.080 | 0.130 | 0.245 |
| 12 | A2,A,B,B,A,A2 | 0.117 | 2.88 | A2 | 30.650 | 30.300 | 31.356 | 29.344 | 3.167 | 2.755 | 5.932 | 6.976 | 11.379 | 7.106 | 8.827 | 13.611 | 0.079 | 0.129 | 0.251 |
| 12 | A2,A,B,B,A,A2 | 0.117 | 2.88 | B1 | 31.260 | 31.383 | 31.943 | 29.997 | 2.968 | 2.792 | 5.861 | 7.173 | 11.087 | 7.203 | 8.973 | 13.683 | 0.079 | 0.130 | 0.248 |
| 12 | A2,A,B,B,A,A2 | 0.117 | 2.88 | B2 | 31.629 | 31.059 | 31.401 | 30.297 | 2.724 | 2.750 | 6.021 | 7.256 | 11.234 | 7.355 | 9.449 | 14.109 | 0.083 | 0.125 | 0.245 |
| 12 | A2,A,B,B,A,A2 | 0.117 | 2.88 | A21 | 30.795 | 30.603 | 29.930 | 30.093 | 2.572 | 2.794 | 5.827 | 7.246 | 10.973 | 7.271 | 9.231 | 13.542 | 0.081 | 0.128 | 0.242 |
| 12 | A2,A,B,B,A,A2 | 0.117 | 2.88 | A22 | 31.225 | 31.461 | 31.027 | 29.843 | 3.036 | 2.680 | 5.877 | 7.146 | 11.277 | 7.291 | 8.980 | 13.886 | 0.077 | 0.127 | 0.244 |
| 13 | A2,B,A,A,B,A2 | 0.128 | 2.88 | A1 | 31.009 | 32.365 | 30.712 | 28.984 | 3.032 | 2.727 | 5.719 | 6.993 | 11.090 | 6.877 | 8.886 | 13.750 | 0.077 | 0.127 | 0.248 |
| 13 | A2,B,A,A,B,A2 | 0.128 | 2.88 | A2 | 31.422 | 31.781 | 31.743 | 30.238 | 3.226 | 2.805 | 6.063 | 7.183 | 11.543 | 7.217 | 9.040 | 13.811 | 0.081 | 0.125 | 0.246 |
| 13 | A2,B,A,A,B,A2 | 0.128 | 2.88 | B1 | 31.474 | 31.043 | 31.144 | 29.236 | 2.992 | 2.652 | 5.939 | 7.336 | 11.096 | 7.301 | 9.346 | 13.728 | 0.084 | 0.132 | 0.247 |
| 13 | A2,B,A,A,B,A2 | 0.128 | 2.88 | B2 | 30.680 | 31.320 | 31.215 | 28.302 | 2.935 | 2.545 | 6.004 | 7.197 | 11.276 | 7.524 | 8.935 | 13.787 | 0.080 | 0.123 | 0.241 |
| 13 | A2,B,A,A,B,A2 | 0.128 | 2.88 | A21 | 31.485 | 31.523 | 31.974 | 29.294 | 3.167 | 2.851 | 5.708 | 7.031 | 11.175 | 6.900 | 9.014 | 13.965 | 0.080 | 0.129 | 0.245 |
| 13 | A2,B,A,A,B,A2 | 0.128 | 2.88 | A22 | 31.400 | 32.101 | 32.204 | 29.551 | 2.984 | 2.737 | 5.881 | 7.078 | 11.038 | 7.322 | 8.942 | 13.820 | 0.079 | 0.128 | 0.243 |
| 14 | A,A2,B,B,A2,A | 0.118 | 2.72 | A1 | 31.177 | 31.945 | 31.296 | 29.268 | 2.845 | 2.466 | 5.817 | 7.037 | 11.020 | 7.101 | 8.967 | 13.500 | 0.083 | 0.128 | 0.243 |
| 14 | A,A2,B,B,A2,A | 0.118 | 2.72 | A2 | 31.180 | 32.016 | 32.197 | 29.330 | 3.013 | 2.364 | 5.696 | 7.178 | 10.999 | 6.791 | 8.993 | 13.573 | 0.078 | 0.125 | 0.243 |
| 14 | A,A2,B,B,A2,A | 0.118 | 2.72 | B1 | 30.366 | 31.819 | 31.764 | 29.139 | 3.356 | 2.635 | 5.988 | 7.060 | 11.078 | 7.122 | 8.899 | 13.621 | 0.080 | 0.127 | 0.243 |
| 14 | A,A2,B,B,A2,A | 0.118 | 2.72 | B2 | 36.575 | 36.087 | 35.874 | 32.865 | 3.375 | 2.930 | 5.911 | 7.090 | 11.127 | 7.248 | 9.134 | 13.646 | 0.077 | 0.127 | 0.241 |
| 14 | A,A2,B,B,A2,A | 0.118 | 2.72 | A21 | 30.775 | 31.805 | 31.345 | 28.524 | 3.117 | 2.448 | 5.790 | 7.133 | 11.204 | 7.262 | 9.010 | 13.689 | 0.080 | 0.126 | 0.242 |
| 14 | A,A2,B,B,A2,A | 0.118 | 2.72 | A22 | 31.288 | 31.792 | 32.311 | 30.672 | 3.157 | 2.738 | 5.757 | 7.167 | 11.063 | 7.145 | 9.059 | 13.643 | 0.078 | 0.127 | 0.244 |
| 15 | B,A2,A,A,A2,B | 0.134 | 3.21 | A1 | 31.012 | 31.589 | 31.346 | 28.116 | 2.815 | 2.647 | 5.999 | 6.992 | 11.111 | 7.351 | 8.992 | 13.679 | 0.081 | 0.125 | 0.241 |
| 15 | B,A2,A,A,A2,B | 0.134 | 3.21 | A2 | 32.029 | 31.489 | 31.912 | 29.340 | 3.182 | 2.728 | 5.871 | 7.252 | 11.193 | 7.328 | 9.009 | 13.684 | 0.079 | 0.128 | 0.243 |
| 15 | B,A2,A,A,A2,B | 0.134 | 3.21 | B1 | 30.242 | 32.677 | 32.082 | 27.681 | 3.030 | 2.311 | 5.742 | 6.990 | 10.726 | 7.247 | 8.922 | 13.675 | 0.078 | 0.125 | 0.242 |
| 15 | B,A2,A,A,A2,B | 0.134 | 3.21 | B2 | 30.033 | 30.987 | 30.444 | 29.087 | 2.786 | 2.453 | 5.885 | 7.449 | 11.038 | 7.234 | 9.295 | 13.750 | 0.078 | 0.129 | 0.243 |
| 15 | B,A2,A,A,A2,B | 0.134 | 3.21 | A21 | 31.728 | 32.149 | 31.554 | 30.377 | 2.951 | 2.628 | 5.772 | 6.922 | 10.959 | 7.376 | 9.020 | 13.724 | 0.079 | 0.129 | 0.246 |
| 15 | B,A2,A,A,A2,B | 0.134 | 3.21 | A22 | 31.725 | 31.426 | 31.897 | 29.723 | 2.789 | 2.682 | 5.595 | 7.206 | 11.087 | 7.253 | 9.421 | 13.679 | 0.079 | 0.130 | 0.242 |
| 16 | A,B,A2,A2,B,A | 0.155 | 3.21 | A1 | 31.323 | 31.705 | 31.439 | 30.017 | 2.895 | 2.862 | 5.765 | 7.045 | 11.242 | 7.175 | 8.948 | 13.880 | 0.082 | 0.130 | 0.248 |
| 16 | A,B,A2,A2,B,A | 0.155 | 3.21 | A2 | 31.478 | 31.048 | 31.856 | 29.163 | 2.794 | 2.119 | 5.886 | 7.004 | 11.274 | 7.203 | 8.872 | 14.024 | 0.081 | 0.125 | 0.247 |
| 16 | A,B,A2,A2,B,A | 0.155 | 3.21 | B1 | 31.314 | 32.201 | 31.756 | 30.849 | 2.939 | 2.909 | 5.999 | 6.958 | 11.407 | 7.206 | 8.880 | 14.066 | 0.081 | 0.127 | 0.249 |
| 16 | A,B,A2,A2,B,A | 0.155 | 3.21 | B2 | 30.603 | 30.867 | 30.902 | 28.529 | 2.968 | 2.428 | 5.841 | 7.045 | 11.142 | 7.377 | 8.912 | 13.865 | 0.076 | 0.124 | 0.240 |
| 16 | A,B,A2,A2,B,A | 0.155 | 3.21 | A21 | 30.693 | 30.395 | 31.164 | 27.654 | 3.020 | 2.465 | 5.921 | 6.946 | 11.181 | 7.315 | 8.819 | 13.754 | 0.081 | 0.127 | 0.243 |
| 16 | A,B,A2,A2,B,A | 0.155 | 3.21 | A22 | 30.717 | 31.297 | 31.053 | 29.483 | 3.147 | 2.663 | 5.951 | 7.108 | 11.238 | 7.361 | 8.948 | 13.634 | 0.081 | 0.126 | 0.243 |
| 17 | B,A,A2,A2,A,B | 0.135 | 3.42 | A1 | 31.919 | 32.099 | 31.728 | 29.396 | 2.950 | 2.605 | 6.073 | 7.150 | 11.296 | 7.391 | 8.969 | 13.828 | 0.082 | 0.126 | 0.247 |
| 17 | B,A,A2,A2,A,B | 0.135 | 3.42 | A2 | 32.114 | 31.263 | 31.204 | 30.366 | 2.929 | 2.810 | 6.051 | 7.084 | 11.153 | 7.493 | 8.850 | 13.819 | 0.081 | 0.128 | 0.245 |
| 17 | B,A,A2,A2,A,B | 0.135 | 3.42 | B1 | 31.464 | 31.203 | 31.606 | 28.978 | 2.938 | 2.626 | 5.696 | 7.192 | 11.104 | 6.946 | 9.224 | 13.564 | 0.076 | 0.126 | 0.238 |
| 17 | B,A,A2,A2,A,B | 0.135 | 3.42 | B2 | 30.222 | 30.660 | 30.548 | 28.347 | 2.743 | 2.570 | 5.907 | 6.980 | 10.864 | 7.341 | 8.831 | 13.366 | 0.079 | 0.129 | 0.243 |
| 17 | B,A,A2,A2,A,B | 0.135 | 3.42 | A21 | 31.008 | 32.102 | 31.162 | 29.898 | 2.643 | 2.630 | 6.056 | 7.366 | 11.012 | 7.312 | 9.309 | 13.970 | 0.079 | 0.131 | 0.248 |
| 17 | B,A,A2,A2,A,B | 0.135 | 3.42 | A22 | 32.251 | 32.657 | 32.220 | 29.492 | 3.251 | 2.828 | 5.831 | 7.131 | 11.312 | 7.411 | 9.151 | 13.596 | 0.081 | 0.129 | 0.245 |
| 18 | A2,A,B,B,A,A2 | 0.169 | 3.42 | A1 | 31.474 | 31.953 | 31.742 | 28.045 | 2.871 | 2.396 | 5.992 | 7.145 | 11.201 | 7.195 | 9.164 | 13.799 | 0.077 | 0.129 | 0.242 |
| 18 | A2,A,B,B,A,A2 | 0.169 | 3.42 | A2 | 31.221 | 31.328 | 32.566 | 29.615 | 3.105 | 2.728 | 5.956 | 7.464 | 11.087 | 7.347 | 9.052 | 13.695 | 0.080 | 0.129 | 0.243 |
| 18 | A2,A,B,B,A,A2 | 0.169 | 3.42 | B1 | 31.992 | 31.192 | 32.148 | 29.622 | 2.930 | 2.625 | 5.999 | 7.169 | 11.279 | 7.175 | 9.052 | 14.247 | 0.075 | 0.126 | 0.243 |
| 18 | A2,A,B,B,A,A2 | 0.169 | 3.42 | B2 | 30.754 | 31.642 | 30.974 | 28.566 | 2.900 | 2.286 | 5.912 | 6.912 | 11.200 | 7.285 | 8.845 | 13.736 | 0.080 | 0.125 | 0.242 |
| 18 | A2,A,B,B,A,A2 | 0.169 | 3.42 | A21 | 30.758 | 31.703 | 32.449 | 29.014 | 3.291 | 2.587 | 6.092 | 6.966 | 11.048 | 7.402 | 8.834 | 13.561 | 0.078 | 0.125 | 0.243 |
| 18 | A2,A,B,B,A,A2 | 0.169 | 3.42 | A22 | 31.707 | 30.749 | 30.763 | 30.474 | 2.767 | 2.594 | 5.992 | 7.260 | 11.081 | 7.250 | 9.259 | 13.749 | 0.082 | 0.131 | 0.246 |
| 19 | A2,B,A,A,B,A2 | 0.159 | 2.86 | A1 | 29.912 | 30.893 | 31.249 | 28.377 | 2.981 | 2.558 | 5.868 | 6.948 | 10.932 | 7.219 | 8.878 | 13.722 | 0.079 | 0.126 | 0.244 |
| 19 | A2,B,A,A,B,A2 | 0.159 | 2.86 | A2 | 31.379 | 30.870 | 30.786 | 29.223 | 2.851 | 2.615 | 6.037 | 7.196 | 11.195 | 7.284 | 9.002 | 13.954 | 0.080 | 0.127 | 0.243 |
| 19 | A2,B,A,A,B,A2 | 0.159 | 2.86 | B1 | 30.495 | 31.923 | 31.784 | 28.880 | 3.119 | 2.549 | 6.039 | 7.100 | 11.117 | 7.719 | 9.111 | 13.890 | 0.081 | 0.128 | 0.243 |
| 19 | A2,B,A,A,B,A2 | 0.159 | 2.86 | B2 | 30.618 | 30.627 | 30.784 | 28.880 | 2.787 | 2.645 | 5.986 | 7.176 | 11.028 | 7.280 | 8.908 | 13.723 | 0.080 | 0.126 | 0.241 |
| 19 | A2,B,A,A,B,A2 | 0.159 | 2.86 | A21 | 30.641 | 30.962 | 30.148 | 28.424 | 2.769 | 2.439 | 5.964 | 7.044 | 11.338 | 7.325 | 9.042 | 13.996 | 0.080 | 0.128 | 0.250 |
| 19 | A2,B,A,A,B,A2 | 0.159 | 2.86 | A22 | 31.279 | 30.857 | 32.192 | 29.277 | 3.191 | 2.766 | 5.987 | 7.209 | 11.207 | 7.243 | 9.008 | 13.770 | 0.081 | 0.127 | 0.245 |
| 20 | A,A2,B,B,A2,A | 0.174 | 2.71 | A1 | 31.145 | 31.651 | 31.883 | 29.324 | 2.993 | 2.681 | 6.047 | 7.259 | 10.899 | 7.537 | 9.059 | 13.521 | 0.084 | 0.135 | 0.253 |
| 20 | A,A2,B,B,A2,A | 0.174 | 2.71 | A2 | 30.778 | 30.206 | 30.220 | 28.307 | 2.604 | 2.611 | 5.879 | 6.942 | 11.041 | 7.266 | 8.917 | 13.659 | 0.082 | 0.127 | 0.246 |
| 20 | A,A2,B,B,A2,A | 0.174 | 2.71 | B1 | 30.977 | 31.319 | 31.100 | 28.261 | 2.785 | 2.419 | 6.190 | 7.440 | 11.104 | 7.439 | 9.327 | 13.962 | 0.081 | 0.126 | 0.239 |
| 20 | A,A2,B,B,A2,A | 0.174 | 2.71 | B2 | 30.020 | 31.077 | 31.089 | 27.613 | 2.757 | 2.484 | 5.964 | 7.161 | 10.870 | 7.146 | 9.054 | 13.353 | 0.078 | 0.126 | 0.244 |
| 20 | A,A2,B,B,A2,A | 0.174 | 2.71 | A21 | 30.517 | 31.045 | 31.547 | 28.539 | 3.256 | 2.653 | 5.845 | 7.254 | 11.350 | 7.406 | 9.038 | 13.717 | 0.081 | 0.134 | 0.246 |
| 20 | A,A2,B,B,A2,A | 0.174 | 2.71 | A22 | 31.624 | 31.597 | 31.683 | 28.907 | 2.969 | 2.455 | 5.667 | 7.419 | 11.285 | 7.183 | 9.110 | 13.932 | 0.081 | 0.130 | 0.252 |
| 21 | B,A2,A,A,A2,B | 0.165 | 2.71 | A1 | 31.054 | 32.097 | 31.246 | 29.761 | 2.977 | 2.714 | 5.691 | 7.124 | 11.505 | 7.175 | 8.925 | 14.044 | 0.078 | 0.128 | 0.249 |
| 21 | B,A2,A,A,A2,B | 0.165 | 2.71 | A2 | 31.822 | 32.340 | 32.325 | 28.682 | 3.141 | 2.512 | 6.049 | 7.279 | 11.239 | 7.176 | 9.192 | 13.780 | 0.079 | 0.127 | 0.241 |
| 21 | B,A2,A,A,A2,B | 0.165 | 2.71 | B1 | 31.578 | 31.351 | 32.633 | 28.139 | 3.132 | 2.542 | 5.915 | 7.068 | 11.180 | 7.027 | 8.955 | 13.928 | 0.078 | 0.126 | 0.241 |
| 21 | B,A2,A,A,A2,B | 0.165 | 2.71 | B2 | 31.529 | 30.770 | 31.873 | 29.073 | 3.166 | 2.404 | 5.845 | 6.903 | 11.617 | 7.059 | 8.855 | 14.375 | 0.076 | 0.124 | 0.247 |
| 21 | B,A2,A,A,A2,B | 0.165 | 2.71 | A21 | 32.469 | 31.926 | 31.682 | 30.128 | 2.901 | 2.727 | 5.918 | 7.196 | 11.126 | 6.933 | 9.397 | 13.845 | 0.081 | 0.130 | 0.245 |
| 21 | B,A2,A,A,A2,B | 0.165 | 2.71 | A22 | 30.420 | 31.460 | 31.190 | 28.588 | 3.053 | 2.627 | 5.921 | 7.104 | 10.950 | 7.112 | 8.935 | 13.634 | 0.082 | 0.127 | 0.246 |
| 22 | A,B,A2,A2,B,A | 0.159 | 2.58 | A1 | 31.229 | 31.720 | 31.393 | 29.366 | 3.160 | 2.485 | 5.897 | 7.126 | 10.947 | 7.465 | 9.051 | 13.701 | 0.081 | 0.126 | 0.244 |
| 22 | A,B,A2,A2,B,A | 0.159 | 2.58 | A2 | 31.511 | 31.258 | 31.807 | 30.576 | 3.239 | 2.818 | 5.943 | 7.131 | 11.238 | 7.256 | 8.909 | 13.602 | 0.079 | 0.127 | 0.244 |
| 22 | A,B,A2,A2,B,A | 0.159 | 2.58 | B1 | 31.222 | 31.461 | 32.402 | 28.635 | 3.070 | 2.411 | 5.842 | 7.099 | 11.117 | 7.184 | 9.034 | 13.789 | 0.080 | 0.126 | 0.241 |
| 22 | A,B,A2,A2,B,A | 0.159 | 2.58 | B2 | 32.111 | 31.756 | 32.098 | 29.504 | 2.957 | 2.587 | 5.685 | 7.029 | 11.172 | 7.039 | 9.093 | 13.611 | 0.078 | 0.125 | 0.243 |
| 22 | A,B,A2,A2,B,A | 0.159 | 2.58 | A21 | 31.861 | 31.776 | 31.351 | 29.559 | 2.960 | 2.529 | 6.283 | 7.437 | 11.210 | 7.464 | 9.371 | 13.752 | 0.085 | 0.129 | 0.246 |
| 22 | A,B,A2,A2,B,A | 0.159 | 2.58 | A22 | 30.933 | 32.315 | 31.812 | 29.526 | 3.161 | 2.607 | 5.676 | 7.248 | 11.090 | 6.941 | 9.332 | 13.816 | 0.080 | 0.130 | 0.246 |
| 23 | B,A,A2,A2,A,B | 0.166 | 2.74 | A1 | 31.315 | 32.298 | 31.916 | 28.884 | 2.972 | 2.677 | 6.105 | 7.087 | 11.266 | 7.435 | 9.032 | 13.815 | 0.080 | 0.127 | 0.247 |
| 23 | B,A,A2,A2,A,B | 0.166 | 2.74 | A2 | 31.361 | 31.823 | 31.591 | 29.445 | 2.895 | 2.584 | 5.875 | 7.529 | 11.501 | 7.348 | 9.338 | 13.968 | 0.079 | 0.129 | 0.244 |
| 23 | B,A,A2,A2,A,B | 0.166 | 2.74 | B1 | 31.945 | 30.881 | 32.181 | 31.019 | 2.993 | 2.983 | 6.021 | 7.107 | 11.076 | 7.181 | 9.107 | 13.619 | 0.079 | 0.127 | 0.243 |
| 23 | B,A,A2,A2,A,B | 0.166 | 2.74 | B2 | 31.532 | 32.241 | 31.925 | 30.638 | 2.947 | 2.787 | 6.103 | 7.173 | 11.123 | 7.328 | 9.024 | 13.509 | 0.081 | 0.128 | 0.247 |
| 23 | B,A,A2,A2,A,B | 0.166 | 2.74 | A21 | 30.479 | 30.927 | 30.773 | 29.149 | 2.847 | 2.753 | 5.854 | 7.111 | 11.293 | 7.007 | 9.046 | 13.659 | 0.079 | 0.127 | 0.242 |
| 23 | B,A,A2,A2,A,B | 0.166 | 2.74 | A22 | 31.436 | 30.921 | 31.519 | 30.599 | 2.925 | 2.765 | 5.981 | 7.320 | 11.030 | 7.541 | 9.346 | 13.757 | 0.082 | 0.126 | 0.242 |
