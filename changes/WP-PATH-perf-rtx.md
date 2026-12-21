# WP-PATH b9: đường đo trên GPU thật (RTX 5060, Windows), issue #177

Bộ công cụ đo các hàng GPU của đăng ký `WP-PATH.md` mục 7 và 7.1 trên máy dev Windows có RTX 5060. Chủ dự án cho phép
dựng đường đo này ngày 2026-12-21. **Chưa có số đo nào**: tệp này chỉ hướng dẫn PM chạy. Người viết bộ công cụ không chạy
gì trên GPU thật hay trên máy của chủ dự án; test của bộ công cụ chạy trên home1 với dữ liệu giả.

Bộ công cụ nằm ở `changes/WP-PATH-perf-rtx/`. Kit Linux `changes/WP-PATH-perf/` không bị sửa tệp nào, nên băm
`KIT_FILES` của nó giữ nguyên.

| tệp | vai trò |
|---|---|
| `run.py` | driver: một lượt đo (`measure`) hay thước đo tải nền (`gauge`), ghi log THÔ |
| `parse.py` | parser: kiểm log bằng bảng khoá `CROSS_RULES`, kết luận theo 7.1 |
| `kitlib.py` | hằng đăng ký, lịch xoay vòng, mã hoá giá trị, băm kit, nhận diện adapter phần mềm |
| `fake_frame_report.py` | `frame_report` giả cho chế độ `--fake` (không GPU, không build) |
| `test_parse.py` | bảng khoá: mỗi ô một đột biến, quét từng trường của từng loại dòng |
| `test_property.py` | mô hình tham chiếu ngẫu nhiên viết độc lập, đột biến cấu trúc và văn bản |
| `test_run.py` | lịch, mã hoá, từ chối adapter, luật nguồn của driver, chạy trọn `--fake` |

## 1. Điều gì đo, điều gì kết luận

Đăng ký không đổi. Ngưỡng, số vòng, số khung, quy tắc khoá và quy tắc gộp hai lượt lấy nguyên từ 7.1 và bảng mục 7.

| hàng | nguồn đăng ký | kết luận có thể có |
|---|---|---|
| `gpu_chart_10k` | bảng mục 7: "GPU: biểu đồ 10.000 đoạn ≤ 0,5 ms (1080p, RTX)", đo bằng `GpuTimings` | ĐẠT / KHÔNG ĐẠT / CHƯA ĐỦ DỮ LIỆU; đây là dòng `VERDICT=` |
| `gpu_chart_10k_msaa` | 7.1 "Chưa đo ở b9": GPU path ở `X4`/`Auto` | BÁO SỐ (tham khảo, chưa có ngưỡng đăng ký) / CHƯA ĐỦ |
| `gpu_path_modes` | 7.1 "Chưa đo ở b9": GPU path ở Off/X4/Auto | BÁO SỐ / CHƯA ĐỦ |
| `cpu_path_modes` | CPU của `frame_report path` ở ba cấu hình | BÁO SỐ / CHƯA ĐỦ; KHÔNG thay số đăng ký của home1 |

Cách tính hàng `gpu_chart_10k` (khoá `Off`, vì `Msaa` mặc định vẫn là `Off` theo 7.1):

- Mỗi vòng sạch cho hai số của cảnh `H3` (biểu đồ 10.000 đoạn, chỉ nét): **tổng** = p50 thời gian GPU của `H3`, và
  **Δ** = p50 `H3` − p50 `blank` cùng vòng.
- `blank` là một hình chữ nhật 1 × 1 dp. Nó gồm chi phí cố định của khung (xoá đích, một lượt vẽ), không gồm path.
- Mỗi số qua `key_status` của 7.1, nhận từ kit Linux:
  - dưới 3 mẫu ⇒ CHƯA ĐỦ;
  - trung vị ≤ 0,5 ms ⇒ ĐẠT;
  - trung vị VÀ giá trị nhỏ nhất > 0,5 ms ⇒ KHÔNG ĐẠT;
  - còn lại ⇒ CHƯA ĐỦ.
- Hàng ĐẠT khi khoá tổng ĐẠT, vì tổng ≥ chi phí của nét.
- Hàng KHÔNG ĐẠT khi khoá Δ KHÔNG ĐẠT, vì Δ ≤ chi phí của nét.
- Mọi trường hợp khác là CHƯA ĐỦ DỮ LIỆU. Không chọn một trong hai số theo ý.
- Một ô D (số tất định lệch giữa các vòng) ở `H3` hay `blank` ⇒ CHƯA ĐỦ.

Hai lượt P1, P2 gộp bằng `combine` của kit Linux: cùng ĐẠT ⇒ ĐẠT, cùng KHÔNG ĐẠT ⇒ KHÔNG ĐẠT, cùng BÁO SỐ ⇒ BÁO SỐ,
còn lại CHƯA ĐỦ DỮ LIỆU. Thiếu lượt, thiếu thước đo ĐẠT, hay log bị từ chối thì không có dòng `VERDICT=`. Khi đó ghi
"chưa đủ dữ liệu", không suy ra kết luận.

**"1080p".** Cảnh của `frame_report` là 1280 × 720 dp; `path-gpu` vẽ ở scale 1,5 nên đích là 1920 × 1080 px. Parser
kiểm `width=1920 height=1080 scale=1.5` [gpu.size].

**Mẫu GPU của một vòng.** Mỗi cảnh có 5 khung khởi động, rồi 200 khung đo, rồi tối đa 8 khung xả để thu mẫu muộn. Mẫu
khớp theo `attempt_id`; p50 theo hạng gần nhất, như `Percentiles::of` của engine. Vòng chỉ dùng được khi đủ 200 mẫu và
không có khung bỏ hay giảm hiệu ứng, mẫu rơi, lượt không đo giờ, hay path bị bỏ [gpu.valid].

**Vòng sạch.** Như 7.1, vòng sạch khi `tải_ngoài < 1,0` lõi (mục 4).

## 2. Không đo được trên Windows (so với kit Linux)

Những mục sau KHÔNG kết luận được ở đây. Kết luận của chúng vẫn là kết luận đã có, hay vẫn là "chưa đo".

- **Các hàng CPU đăng ký của 7.1**: `hit_cpu_per_vertex`, `miss_stroke_per_segment`, `ns_le_u`, `acount`, I-P9.
  Ngưỡng của chúng gắn với home1: 1 đơn vị công = 1 ns release trên home1. Các probe `cfg(test)` (`tessellate_units`,
  `sweep_activity`) chạy qua `cargo test` của kit Linux, không qua `frame_report`. Hàng `cpu_path_modes` ở đây chỉ báo
  số CPU của máy dev; nó in kèm trạng thái so 2 µs/đoạn và I-P11 để tham khảo.
- **`path-clip-probe` trên adapter thật**: chưa có chế độ đo nào cho nó. Vẫn "chưa đo".
- **`Msaa::Auto` làm mặc định** (nợ #116): ngoài phạm vi. Đây là quyết định sản phẩm, không phải số đo.
- **Chống nhiễu kiểu Linux**: Windows không có `taskset` (ghim lõi), `/proc/loadavg`, `/proc/stat` hay
  `LP_NUM_THREADS`. Chúng được thay bằng `GetSystemTimes` và `GetProcessTimes` (mục 4) và thước đo riêng. Driver không
  ghim lõi.
- **Kiểm OOM**: không thử OOM thật. Cảnh giữ đúng kích thước đăng ký.

## 3. Cách chạy (cho PM)

Mọi lệnh chạy trong Git Bash, từ worktree `<worktree>` (hay worktree chứa commit đã duyệt).

### 3.0 Điều kiện máy

Lượt không đạt các điều kiện này thì không dùng; parser từ chối phần nó kiểm được.

- **Cắm sạc.** Driver đọc `GetSystemPowerStatus`; `ac_power=0` ⇒ [meta.power].
- **Chế độ năng lượng** "High performance" hay "Balanced". Driver ghi `powercfg /getactivescheme` vào `power_plan`. Không
  dùng "Power saver". Hai lượt phải cùng chế độ (so bằng mắt ở phần đầu báo cáo).
- **Đóng ứng dụng nặng**: trình duyệt nhiều tab, IDE đang index, Teams/Zoom, game, OBS, máy ảo, Windows Update đang cài.
- **Không chạy song song** với build hay bench nào. Driver ghi danh sách `cargo`, `rustc`, `clippy-driver`, `rustdoc`,
  `frame_report`, `link`, `lld-link`, `rust-lld` ở đầu và cuối lượt. Có một tiến trình nào ⇒ [run.others], lượt không
  dùng. `gpu-run.sh` giữ `gpu.lock` nên không có lượt GPU nào khác chạy cùng.
- **Màn hình**: để máy ở desktop, không chơi video, không khoá màn hình hay ngủ giữa lượt. Tắt ngủ trong khoảng 1 giờ.
- **Cây sạch**: lượt thật chỉ chạy khi `git status` sạch ở `Cargo.toml`, `Cargo.lock`, `crates/`,
  `changes/WP-PATH-perf-rtx/`, `changes/WP-PATH-perf/` [meta.head]. Binary đo phải đúng là của HEAD.

### 3.1 Thử trọn quy trình bằng dữ liệu giả (không GPU, không khoá, ~2 phút)

```sh
cd /d/maconsw/wt/eng-path-rtx
D=/d/maconsw/pm/macon-engine/results/pathb9-rtx-fake
python changes/WP-PATH-perf-rtx/run.py gauge --fake --out $D
python changes/WP-PATH-perf-rtx/run.py measure --fake --run P1 --out $D
python changes/WP-PATH-perf-rtx/run.py measure --fake --run P2 --out $D
python changes/WP-PATH-perf-rtx/parse.py --allow-fake --verdict $D/rtx-P1.log $D/rtx-P2.log --gauge $D/rtx-gauge.log
```

- Đúng là mọi dòng máy đọc in dạng `FAKE ...` và mã thoát là 7 (hay 8). Không có dòng `VERDICT=`.
- Trên Windows, thước đo `--fake` dùng bộ đếm THẬT (chỉ `frame_report` là giả). Nếu máy chưa yên, parser có thể dừng ở
  `PARSE_ERROR ... [gauge.pass]` (mã 2). Bước thử vẫn đã chạy qua mọi nhánh; chạy lại khi máy yên để thấy mã 7.
- Thêm `--fake-counters` (chỉ đi với `--fake`) thì bộ đếm cũng là số tổng hợp tất định: tải ngoài của vòng đúng bằng
  `--fake-load`, không phụ thuộc tải nền thật. Unit test của bộ công cụ luôn dùng nó. Log ghi `counters=fake`; lượt thật
  phải có `counters=windows` [meta.real]. Bước thử ở đây KHÔNG thêm cờ này, vì mục đích là chạy bộ đếm thật.
- Thư mục `--out` phải chưa có log cùng tên: driver không ghi đè. Muốn chạy lại thì xoá thư mục giả.
- `measure --fake` dùng `fake_frame_report.py`, không build. Bước này kiểm Python, ctypes của Windows (`GetSystemTimes`,
  `GetProcessTimes`), `tasklist`, `powercfg`, `nvidia-smi` và quyền ghi thư mục, trước khi giữ khoá GPU.

### 3.2 Thước đo tải nền (CPU, không GPU, ~2 phút)

Thước đo kiểm cách đo `tải_ngoài` mới trên chính máy này: 6 vòng, mỗi vòng 10 s, k = 0 1 2 2 1 0 tiến trình bận, dải
của WP-MSAA 7.3. Nó không cần khoá GPU, nhưng cần máy yên như mục 3.0.

```sh
cd /d/maconsw/wt/eng-path-rtx
python changes/WP-PATH-perf-rtx/run.py gauge --out /d/maconsw/pm/macon-engine/results/pathb9-rtx
python changes/WP-PATH-perf-rtx/parse.py --gauge /d/maconsw/pm/macon-engine/results/pathb9-rtx/rtx-gauge.log
```

Cần `GAUGE=PASS`. `FAIL` thì đóng thêm ứng dụng rồi chạy lại vào thư mục mới. Nếu vẫn `FAIL`, dừng: cách đo tải chưa
dùng được trên máy này, và kết luận là "chưa đủ dữ liệu".

Ngoài dải tải, parser kiểm thời lượng của từng lần chạy busy (`RTX_META seconds=`, dòng `BUSY ... elapsed_ns=`):

- thời lượng đặt đúng 10 s ở thước đo thật, không dung sai (đăng ký của kit, `kitlib.GAUGE_SECONDS`) [gauge.seconds];
- không quá hạn (`RUN_END timeout=0`) [gauge.timeout];
- thời gian thực tế: vòng bận của tiến trình con chạy từ S tới S + 0,5 s, và thời gian tường driver đo nằm giữa con số
  đó và S + 5 s [gauge.elapsed]. Đây là giới hạn hợp lệ của log, không phải tiêu chí nghiệm thu.

### 3.3 Hai lượt đo (GPU thật, mỗi lượt một lần `gpu-run.sh`)

```sh
bash /d/maconsw/pm/tools/gpu-run.sh /d/maconsw/wt/eng-path-rtx pathb9-rtx-p1 "python changes/WP-PATH-perf-rtx/run.py measure --run P1 --out /d/maconsw/pm/macon-engine/results/pathb9-rtx" 5400
bash /d/maconsw/pm/tools/gpu-run.sh /d/maconsw/wt/eng-path-rtx pathb9-rtx-p2 "python changes/WP-PATH-perf-rtx/run.py measure --run P2 --out /d/maconsw/pm/macon-engine/results/pathb9-rtx" 5400
```

- Chạy P2 sau khi P1 xong, không cùng lúc. Nên nghỉ 5–10 phút giữa hai lượt để GPU nguội.
- `gpu-run.sh` lấy `gpu.lock`, đặt `CARGO_TARGET_DIR=<wt>/target-gpu` và `CARGO_BUILD_JOBS=2`, ghi
  `results/gpu-<tên>.log`, xoá khoá và `target-gpu` khi xong. Nó xuất hai biến cho driver: `MACON_GPU_LOCK` (đường dẫn
  khoá) và `MACON_GPU_LOCK_TAG` (thẻ `gpu-<tên> HH:MM:SS pid=<pid>`), và ghi đúng thẻ đó làm nội dung tệp khoá.
- Driver chỉ ĐỌC tệp khoá, không tạo, sửa hay xoá nó. Lượt thật chạy khi tệp khoá có VÀ nội dung (bỏ khoảng trắng cuối)
  bằng thẻ. Thiếu một trong hai biến, thẻ sai dạng, không có tệp, khoá cũ (thẻ của lần gpu-run.sh trước), khoá của tiến
  trình khác hay tệp tuỳ ý ⇒ từ chối, mã 2, chưa ghi log.
- Driver đọc lại khoá trước vòng đầu, sau mỗi vòng và cuối lượt (dòng `LOCK_CHECK`). Khoá đổi hay mất giữa lượt ⇒ dừng,
  mã 5, `RTX_END status=failed`. Parser kiểm lại các dòng này [lock.held] và, ở `--verdict`, khoảng
  `[started, ended]` của P1 và P2 không chồng nhau [run.overlap]: hai driver chạy cùng lúc trong CÙNG một khoá (cùng
  thẻ) bị bắt ở đây, vì khoá của chúng còn nguyên.
- `--fake` không có `MACON_GPU_LOCK_TAG` thì chạy ngoài khoá (`lock_tag=-`). Có thẻ thì kiểm khoá y như lượt thật.
- Mỗi lượt build release lại, vì `target-gpu` bị xoá sau lượt trước. Build nằm NGOÀI ảnh chụp tải.
- Thời gian dự kiến cho mỗi lượt (ước lượng, chưa đo trên máy này):
  - build release `frame_report` với 2 job: ~5–15 phút;
  - 5 vòng × 3 cấu hình × (`path` 60 khung + `path-gpu` 4 cảnh × 213 khung): ~5–20 phút.
  - Timeout 5400 s là để dư. Gặp `GPU_EXIT=124` nghĩa là quá hạn: xem log.
- Lượt 1 có thể in tên RTX khác "RTX 5060" (ví dụ "NVIDIA GeForce RTX 5060 Laptop GPU"). Tên chỉ cần CHỨA chuỗi
  `--expect-adapter` (mặc định `RTX 5060`).

Driver in dòng cuối `RTX_LOG path=... sha256=... status=ok|refused|failed`. Mã thoát của driver:

| mã | nghĩa |
|---|---|
| 0 | xong |
| 2 | điều kiện chạy sai: không Windows, khoá sai (mục 3.3), cây bẩn, build lỗi, log đã có |
| 3 | adapter bị TỪ CHỐI: phần mềm/WARP/llvmpipe, không phải `DiscreteGpu`, tên không chứa `RTX 5060`, hay không có timestamp. Tên adapter in trong log ở khối `ADAPTER_CHECK` và dòng `REFUSED` |
| 4 | một lần chạy `frame_report` lỗi hay quá hạn |
| 5 | khoá GPU đổi hay mất giữa lượt (`LOCK_CHECK` ghi nội dung khác thẻ) |

### 3.4 Kết luận

```sh
cd /d/maconsw/wt/eng-path-rtx
R=/d/maconsw/pm/macon-engine/results/pathb9-rtx
python changes/WP-PATH-perf-rtx/parse.py --run $R/rtx-P1.log
python changes/WP-PATH-perf-rtx/parse.py --run $R/rtx-P2.log
python changes/WP-PATH-perf-rtx/parse.py --verdict $R/rtx-P1.log $R/rtx-P2.log --gauge $R/rtx-gauge.log
```

Mã thoát và dòng cần đọc:

- **0**: có kết luận. Đọc dòng `VERDICT=` (hàng đăng ký) và các dòng `RTX_VERDICT` (bốn hàng).
- **1**: có ô D (số tất định lệch giữa các vòng). Hàng bị ảnh hưởng là CHƯA ĐỦ; báo kèm các dòng
  `PATH_DETERMINISTIC_DIFF`.
- **2**: log bị từ chối (`PARSE_ERROR ... [mã ô]`). Lượt đó không dùng. Chạy lại lượt mới vào thư mục mới, không sửa log.

Báo cáo ghi nguyên văn đầu ra của `--verdict`, kèm `gpu-pathb9-rtx-p1.log` và `gpu-pathb9-rtx-p2.log` của `gpu-run.sh`.

## 4. Log thô và cách đo tải

Một lượt `measure` có hai phần.

**Metadata** `RTX_META`:

- HEAD, cây sạch, băm kit, băm parser Linux đã ghim;
- SHA-256 của `frame_report.rs`, `path_fixtures.rs` và tệp chạy;
- host, OS, Python, tên CPU, số luồng, `rustc -V`;
- chế độ năng lượng, nguồn điện, adapter mong đợi, nội dung tệp khoá (`lock`) và thẻ của lượt (`lock_tag`),
  `CARGO_TARGET_DIR`, giờ UTC bắt đầu; `counters` (`windows` hay `fake`).

**Các khối theo thứ tự**:

1. Khối `ADAPTER_CHECK`: stdout nguyên văn của `frame_report path-gpu --adapter-only --msaa off`.
2. `OTHERS_START`, rồi `LOCK_CHECK phase=start`.
3. Với mỗi vòng r:
   - `== round r start` (ảnh chụp CPU);
   - lần lượt 6 lần chạy theo `kitlib.schedule(r)`: cấu hình MSAA thứ k của vòng r là `[Off, X4, Auto][(k + r) mod 3]`,
     mỗi cấu hình chạy `path --rounds 1 --frames 60 --first-round r --msaa M` rồi `path-gpu --rounds 1 --first-round r
     --msaa M`. Mỗi lần chạy có đầu phần `=== round r run i ...`, stdout nguyên byte, rồi `RUN_END` (mã thoát, CPU của
     tiến trình con, số dòng, SHA-256 của stdout); stderr nằm sau, ở các dòng `STDERR` đã mã hoá;
   - `== round r done`;
   - `NVSMI`: nhiệt độ, xung, công suất, đọc NGOÀI ảnh chụp;
   - `LOCK_CHECK phase=round<r>`: nội dung tệp khoá lúc này.
4. `OTHERS_END`, `LOCK_CHECK phase=end`, rồi `RTX_END status=ok ended=<giờ UTC>`.

Lượt `--fake` ngoài khoá (`lock_tag=-`) không có dòng `LOCK_CHECK`.

**Thứ tự xoay vòng.** Thứ tự cảnh `hit` của `path` và thứ tự khối `miss`/`hit` xoay theo `--first-round` như kit Linux
đã đăng ký (7.1). Thứ tự bốn cảnh `blank`, `H1`, `H2`, `H3` của `path-gpu` xoay theo vòng (`kitlib.gpu_scene_order`).

**Đo tải.** Công thức của WP-MSAA 7.3: `tải_ngoài = (Δbusy − Δcây) / Δt`, đơn vị lõi.

- busy = kernel + user − idle của `GetSystemTimes`, cộng mọi bộ xử lý, đơn vị 100 ns.
- cây = CPU của driver (`GetProcessTimes` trên tiến trình hiện tại) + CPU của các lần chạy đã xong trong vòng
  (`GetProcessTimes` trên handle tiến trình con sau khi nó thoát).
- Δt lấy từ `time.perf_counter_ns()`.

Parser kiểm tính nhất quán của các số này:

- Σ thời gian CPU / (Δt · số luồng) trong 1 ± 2 % [snap.cpus];
- Δcây ≤ Δbusy + 0,1 s [snap.tree];
- Δchildren = Σ CPU của các `RUN_END` trong vòng [snap.children];
- khoảng giữa hai vòng ≤ 120 s [snap.gap].

## 5. Chống lệch với kit Linux

- `parse.py` IMPORT phần dùng chung từ `changes/WP-PATH-perf/parse.py`, không chép: tách trường, `SCHEMA` của dòng
  `PATHM`, hằng đăng ký, số học hữu tỉ, `key_status`, `combine`, kiểm chuỗi khung, dải thước đo.
- Trước khi import, nó so SHA-256 của tệp đó (CRLF đổi LF) với `LINUX_PARSE_SHA256`. Khác thì PARSE_ERROR [kit.linux].
  Mọi sửa ở kit Linux buộc xem lại phần dùng chung rồi ghim lại (`test_pins_the_linux_parser`).
- Băm này nằm trong `RTX_META linux_parse=` của mọi log [meta.linux]. Băm của chính kit này nằm ở `kit=` [meta.kit]:
  log phải đọc bằng parser của đúng kit đã đo.
- `test_run.py` đối chiếu lịch xoay cảnh GPU và tập ký tự mã hoá của `kitlib` với chuỗi nguồn của `frame_report.rs`.

## 6. Thay đổi ở `frame_report` (chỉ thêm)

Issue #177 cần đo GPU của path ở 1080p và ở ba cấu hình MSAA. `frame_report` trước đó không có chế độ nào làm việc này:

- `path` không chọn được MSAA;
- không chế độ nào đo thời gian GPU của path ở 1080p.

Vá ngoài repo thì mã đo không qua CI (fmt, clippy, build), và PM phải dựng cây riêng. Vì vậy thay đổi được đặt trong
`crates/macon-engine/examples/frame_report.rs` và chỉ THÊM:

- **`--msaa off|x4|auto`** cho `path` và `path-gpu`. Mặc định `off`. Khi có cờ, `path` in thêm một dòng `PATHG config`
  (adapter, backend, loại thiết bị, driver, có timestamp không, cờ `--software`) sau tiêu đề. Không có cờ thì đầu ra của
  `path` giống từng byte như trước; kit Linux gọi `path` không có cờ.
- **Chế độ mới `path-gpu`**: cảnh `blank` và ba cảnh `H1`, `H2`, `H3` của `path`. Mức `GpuTimings`, scale 1,5,
  5 + 200 + ≤ 8 khung mỗi cảnh. In `PATHG config`, một dòng `PATHG gpu` mỗi cảnh mỗi vòng (đủ danh sách mẫu GPU), rồi
  `PATHG done`. `--adapter-only` chỉ in `PATHG config` và `PATHG done`; driver dùng nó để kiểm adapter trước khi đo.
- **`--first-round`** nay nhận cả `path-gpu`. Thông báo lỗi cũ giữ nguyên.

Mọi chuỗi mà `changes/WP-PATH-perf/test_parse.py` kiểm trong `frame_report.rs` giữ nguyên số lần xuất hiện. Không thêm
`pub`; không đổi Cargo, CI, golden.

## 7. Rủi ro và giới hạn

- **Nhiễu nền của Windows** (dịch vụ, Defender, indexer): chỉ thấy được qua `tải_ngoài`. Vòng bẩn bị loại; dưới 3 vòng
  sạch ⇒ CHƯA ĐỦ. Không có cách ghim lõi như Linux.
- **DPC/ISR** (driver mạng, âm thanh, GPU): tính vào `kernel` nên thành tải ngoài. Thước đo kiểm điều này ở k = 0. Một
  vòng có bão DPC sẽ bị loại chứ không lọt vào số đo. DPC kéo dài trong cả vòng vẫn có thể làm chậm khung mà dưới 1 lõi;
  không phát hiện được.
- **Nhiệt và xung GPU**: p50 GPU phụ thuộc boost clock. `NVSMI` ghi nhiệt độ, xung SM, công suất ở cuối mỗi vòng để đọc
  bằng mắt. Parser không loại vòng theo nhiệt, vì đăng ký không có tiêu chí đó. Laptop nóng hay chế độ "Silent" của hãng
  có thể làm số cao hơn máy để bàn.
- **Độ phân giải tick**: `GetSystemTimes` và `GetProcessTimes` đếm theo tick lập lịch (~15,6 ms). Sai số làm tròn của
  Δcây được bù bằng 0,1 s [snap.tree]. Với vòng ~30 s, sai số tải < 0,01 lõi.
- **CPU tiến trình con** lấy bằng `GetProcessTimes(proc._handle)`, một thuộc tính nội bộ của `subprocess.Popen` trên
  Windows. Đổi phiên bản Python lớn có thể làm hỏng nó; khi đó driver dừng với lỗi chứ không ghi số sai.
- **Timestamp query** đo thời gian của các lượt vẽ có `GpuTimings`, không gồm present hay compositor. Đó là đại lượng mà
  mục 7 đăng ký ("đo bằng `GpuTimings`").
- **Adapter**: driver từ chối adapter phần mềm. Nhưng `wgpu` có thể chọn GPU tích hợp trên laptop hai GPU; khi đó lượt bị
  từ chối với `device_type=IntegratedGpu`. Sửa bằng cài đặt "High performance GPU" của Windows cho `frame_report.exe`
  hay `python.exe`, rồi chạy lại.
- **Chưa kiểm trên Windows thật**: nhánh ctypes, `tasklist`, `powercfg`, `nvidia-smi`, `GetSystemPowerStatus` chỉ được
  viết theo tài liệu API. Test trên home1 (Linux) chạy nhánh giả. Bước 3.1 là lần đầu các nhánh này chạy.

## 8. Kiểm của bộ công cụ (home1, không GPU)

```sh
python3 -m unittest discover -s changes/WP-PATH-perf-rtx -p "test_*.py"
```

- `test_parse.py`: mỗi mã ô của `CROSS_RULES` có ít nhất một đột biến và cho đúng loại kết quả (E ⇒ mã 2, D ⇒ mã 1,
  V ⇒ mã 2, I ⇒ CHƯA ĐỦ). Quét mọi trường của mọi loại dòng: xoá, lặp, giá trị sai miền ⇒ mã 2. Có các ca kết luận
  biên (KHÔNG ĐẠT, tổng KHÔNG ĐẠT nhưng Δ ĐẠT ⇒ CHƯA ĐỦ, mọi vòng bẩn ⇒ CHƯA ĐỦ).
- `test_property.py`: bộ sinh log và mô hình tham chiếu viết độc lập với parser (trung vị, hạng gần nhất, quy tắc khoá,
  gộp hai lượt của riêng nó). Các số quanh 0,5 ms và quanh tải 1,0 lõi. Đột biến cấu trúc thì mô hình tính lại; đột
  biến văn bản trên dòng cấu trúc thì phải bị từ chối. Seed: `RTX_PROP_SEED`; số ca: `RTX_PROP_SCALE`.
- `test_run.py`: lịch, mã hoá, từ chối adapter phần mềm/tích hợp (exit 3, tên adapter trong log), luật nguồn (không
  `taskset`, `/proc/`, không ghi/xoá khoá, không ghi đè log), chạy trọn `--fake`.
