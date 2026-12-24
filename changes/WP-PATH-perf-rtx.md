# WP-PATH b9: đường đo trên GPU thật (RTX 5060, Windows), issue #177

Bộ công cụ đo các hàng GPU của đăng ký `WP-PATH.md` mục 7 và 7.1 trên máy dev Windows có RTX 5060. Chủ dự án cho phép
dựng đường đo này ngày 2026-12-21. **Chưa có số đo nào**: tệp này chỉ hướng dẫn PM chạy. Người viết bộ công cụ không chạy
gì trên GPU thật hay trên máy của chủ dự án; test của bộ công cụ chạy trên home1 với dữ liệu giả.

Bộ công cụ nằm ở `changes/WP-PATH-perf-rtx/`. Kit Linux `changes/WP-PATH-perf/` không bị sửa tệp nào, nên băm
`KIT_FILES` của nó giữ nguyên.

| tệp | vai trò |
|---|---|
| `run.py` | driver: một lượt đo (`measure`) hay thước đo tải nền (`gauge`), ghi log THÔ |
| `gpulock.py` | NƠI DUY NHẤT kiểm khoá GPU: bảng điều kiện, `Guard.with_gpu_lock` quanh mọi tiến trình dùng GPU (mục 3.3) |
| `proctree.py` | cây tiến trình con do hệ điều hành giữ: Windows Job Object (KILL_ON_JOB_CLOSE, tạo treo rồi gán, xác minh `ActiveProcesses` = 0), POSIX nhóm tiến trình riêng (`killpg`, xác minh nhóm trống); không dừng hay kiểm theo pid (mục 3.3) |
| `sysquery.py` | đường DUY NHẤT hỏi trạng thái tiến trình/GPU bằng lệnh ngoài: truy vấn không chứng minh được là đã thành công ⇒ lỗi, không bao giờ thành "0 tiến trình" (mục 3.3); lệnh tay tìm tiến trình còn sót (mục 7, bước 5, 6) |
| `provenance.py` | NƠI DUY NHẤT kiểm cây sạch và ghim đầu vào build theo git: HEAD, tree, toolchain, băm tệp chạy (mục 3.0) |
| `parse.py` | parser: kiểm log bằng bảng khoá `CROSS_RULES`, đòi bằng chứng bước 6 cho log thật (mục 3), báo số liệu, kết luận một hàng `gpu_chart_10k` (mục 1) |
| `kitlib.py` | hằng đăng ký, lịch xoay vòng, mã hoá giá trị, băm kit, nhận diện adapter phần mềm |
| `session.sh` | cả buổi đo bằng một lệnh, dừng ở bước lỗi đầu tiên (mục 3.5); không nằm trong băm kit (băm chỉ gồm `.py`), được ghim qua HEAD |
| `fake_frame_report.py` | `frame_report` giả cho chế độ `--fake` (không GPU, không build) |
| `test_parse.py` | bảng khoá: mỗi ô một đột biến, quét từng trường của từng loại dòng, định danh adapter |
| `test_property.py` | mô hình tham chiếu ngẫu nhiên viết độc lập, đột biến cấu trúc và văn bản |
| `test_run.py` | lịch, mã hoá, từ chối adapter, khoá (tệp, thẻ), tiến trình con không thu hồi được (mã 6), cờ thời gian, ghim HEAD, chạy trọn `--fake` |
| `test_proctree.py` | thu hồi cả cây: logic Job Object với `JobApi` giả, cây ba cấp thật trên POSIX (trung gian đã thoát, cháu còn sống), lần chạy và build quá hạn, chèn lỗi vét cạn theo bảng trạng thái (mục 3.3), đột biến của cơ chế; kiểm tay Windows (mục 7, bước 6) |
| `test_sysquery.py` | tiêm lỗi vào từng chỗ hỏi trạng thái bằng lệnh ngoài, đột biến của các phép kiểm |
| `test_gpulock.py` | bảng trạng thái khoá × điểm kiểm, mô hình tham chiếu ngẫu nhiên, đột biến, gpu-run.sh giả với `ps` thật |
| `test_session.py` | `session.sh` với lệnh giả: thứ tự, đối số, từng tiêu chí của bước 1-5, dừng và hoàn tác khi lỗi hay có tín hiệu, khoá của lượt khác; bước 0-5 với kit thật trong repo tạm |
| `test_provenance.py` | repo git nhỏ: ca cây bẩn bắt buộc, mô hình tham chiếu ngẫu nhiên của `git status`, đột biến |

## 1. Điều gì đo, điều gì kết luận

Đăng ký không đổi. Số vòng, số khung, phép lọc vòng sạch lấy nguyên từ 7.1. **Bộ công cụ không
tự đặt tiêu chí nghiệm thu ** (quyết định của PM, mục 4 của Codex pathb9rtx-r1). Từ 2026-12-22, 7.1 có tiêu chí cho MỘT hàng ở
đây, `gpu_chart_10k` (mục 1.1), đăng ký trước mọi số đo. Parser đã cài nó (`CONCLUDED_ROWS`, 2026-12-24, trước mọi số đo).
Các hàng khác không có tiêu chí áp dụng được: X4/Auto,
H1, H2 chỉ là số liệu, và các hàng CPU đăng ký gắn với home1 (1 đơn vị công = 1 ns release home1).

| hàng | nguồn | parser in |
|---|---|---|
| `gpu_chart_10k` | bảng mục 7 (ngưỡng), 7.1 (tiêu chí đăng ký 2026-12-22) | `Off:H3` có kết luận (`ĐẠT`/`KHÔNG_ĐẠT`/`CHƯA_ĐỦ_DỮ_LIỆU`); `Off:H3-blank` là số liệu, nhãn `CHƯA_ĐĂNG_KÝ` |
| `gpu_chart_10k_msaa` | 7.1 "Chưa đo ở b9": GPU path ở `X4`/`Auto` | số liệu `X4`/`Auto` × `H3`, `H3-blank`, nhãn `CHƯA_ĐĂNG_KÝ` |
| `gpu_path_modes` | 7.1 "Chưa đo ở b9": GPU path ở Off/X4/Auto | số liệu ba cấu hình × `blank`, `H1`, `H2`, `H1-blank`, `H2-blank`, nhãn `CHƯA_ĐĂNG_KÝ` |
| `cpu_path_modes` | CPU của `frame_report path` ở ba cấu hình (máy dev) | số liệu, nhãn `CHƯA_ĐĂNG_KÝ`; KHÔNG thay số đăng ký của home1 |

Mỗi khoá một dòng `RTX_DATA` (mỗi lượt):

- `used` = số vòng dùng được / 5. Vòng dùng được khi sạch (`tải_ngoài < 1,0` lõi, như 7.1) và mẫu của vòng hợp lệ
  [gpu.valid];
- khoá GPU tuyệt đối (vd. `Off:H3`): `n` = số mẫu GPU từng khung của các vòng dùng được (200 mỗi vòng), `p50`, `p95`,
  `p99` theo hạng gần nhất trên các mẫu đó;
- mọi khoá: `round_median`, `round_min`, `round_max` của số theo vòng (p50 GPU của vòng; với khoá `-blank`:
  p50 cảnh − p50 `blank` cùng vòng; với khoá CPU: như kit Linux);
- khoá `-blank` và khoá CPU không có phân vị gộp (`p50=- p95=- p99=-`, `n` = số vòng);
- `det=1` khi có ô D (số tất định lệch giữa các vòng) ở cảnh của khoá.

Dòng `RTX_ROW` của mỗi hàng ghi `data=ĐỦ_3_VÒNG` khi mọi khoá có ≥ 3 vòng dùng được và `det=0`, không thì
`data=THIẾU_VÒNG`. Đây là tình trạng số liệu, không phải ĐẠT hay KHÔNG ĐẠT.

`--verdict` in số của hai lượt cạnh nhau, rồi `VERDICT=<kết luận của gpu_chart_10k> concluded=gpu_chart_10k
data_only=<ba hàng còn lại>`. Ô D ở `Off:H3` (số tất định lệch giữa các vòng) ⇒ lượt đó `CHƯA_ĐỦ_DỮ_LIỆU`, theo quy tắc
số tất định của 7.1 ("lệch ⇒ ... hàng dựa trên số đó là CHƯA ĐỦ DỮ LIỆU"). Dòng VERDICT ghi thêm `wgpu_backend=` là giá trị
`WGPU_BACKEND` của lượt đo (`-` khi không đặt; hai lượt phải giống nhau). P1 và P2 đo với `WGPU_BACKEND=vulkan` (mục 3.3,
3.5). 7.1 không đặt điều kiện về backend, nên `wgpu_backend=-` không đổi kết luận. Đó là backend được XIN, `backend=unverified`
giữ nguyên. Thiếu lượt, thước đo không `PASS`, hay log bị từ chối thì không có dòng `VERDICT=`.

**Δ so `blank` không phải cận.** `blank` (một hình chữ nhật 1 × 1 dp) và `H3` đo ở các khung riêng. Chưa có cơ sở đo
lường nào cho thấy `p50(H3) − p50(blank)` là cận dưới hay cận trên của chi phí GPU của nét. Bản trước của parser dùng nó
làm cận dưới để trả KHÔNG ĐẠT; nhánh đó đã bỏ. Δ chỉ còn là một con số để đọc.

### 1.1 Tiêu chí GPU (PM đã đăng ký 2026-12-22, trước mọi số đo)

Bản có hiệu lực là `changes/WP-PATH.md` mục 7.1 (commit riêng, chưa có số nào khi đăng ký); phần dưới là đề xuất mà nó theo.
Parser đã cài (`CONCLUDED_ROWS`), bảng quyết định ở `test_property.ChartCriterionTest`.

- Đại lượng: p50 thời gian GPU theo `GpuTimings` của mỗi vòng, cảnh `H3` (biểu đồ 10.000 đoạn, chỉ nét), 1920 × 1080 px,
  `Msaa::Off`, 200 khung sau 5 khung khởi động; vòng dùng được như trên.
- Quy tắc một lượt: quy tắc hàng thời gian đã có của 7.1 với ngưỡng 0,5 ms của bảng mục 7: < 3 vòng dùng được ⇒ CHƯA
  ĐỦ DỮ LIỆU; trung vị qua vòng ≤ 0,5 ms ⇒ ĐẠT; trung vị VÀ nhỏ nhất > 0,5 ms ⇒ KHÔNG ĐẠT; còn lại CHƯA ĐỦ DỮ LIỆU.
  Hai lượt: cùng ĐẠT ⇒ ĐẠT, cùng KHÔNG ĐẠT ⇒ KHÔNG ĐẠT, còn lại CHƯA ĐỦ DỮ LIỆU.
- Lý do chọn khung `H3` toàn phần chứ không phải Δ: `GpuTimings` đo các lượt vẽ của khung có biểu đồ; đó là đại lượng
  "đo bằng `GpuTimings`" của bảng mục 7. Số này gồm cả phần cố định của khung (xoá đích, một lượt vẽ), nên ĐẠT chặt hơn
  đòi hỏi, còn KHÔNG ĐẠT có thể do phần cố định.
- `X4`, `Auto`, `H1`, `H2`: giữ là số liệu, vì bảng mục 7 không có ngưỡng cho chúng.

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
  số CPU của máy dev, không so với ngưỡng nào (kể cả 2 µs/đoạn); số khung và số khung app tự xin của đợt 1 (đại lượng của
  I-P11) in kèm để đọc, không kết luận.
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
- **Cây sạch TOÀN BỘ** (mục 1 của Codex pathb9rtx-r4; `provenance.py`). Binary đo phải đúng là của HEAD. Không có
  danh sách tệp viết tay (bản trước kiểm 5 đường dẫn và bỏ sót `rust-toolchain.toml`): git là nguồn sự thật.
  - `git status --porcelain=v1 -z --untracked-files=all` phải rỗng: mọi tệp đã theo dõi bị sửa, xoá, đổi tên hay đã
    stage, và mọi tệp CHƯA theo dõi (`.rs` mới, `.cargo/config.toml`, `rust-toolchain`...) làm cây bẩn.
  - Miễn trừ duy nhất: tệp CHƯA theo dõi trong thư mục `--out` và `CARGO_TARGET_DIR` (gpu-run.sh đặt
    `<worktree>/target-gpu`, thư mục này không có trong `.gitignore`). Thư mục miễn trừ nằm trong repo phải là thư mục
    cấp một, tên không bắt đầu bằng `.`, không chứa tệp đã theo dõi; sai ⇒ mã 2. Nằm ngoài repo (như `<results>`) thì
    không cần miễn trừ. Tệp bị bỏ qua theo `.gitignore` (`/target`, `__pycache__/`...) hay `info/exclude` không hiện ở
    `git status` nên không được xét (mục 7).
  - Cờ che thay đổi (mục 3 của Codex pathb9rtx-r5): tệp đã theo dõi có cờ `assume-unchanged` hay `skip-worktree` (kể
    cả do sparse checkout) bị `git status` bỏ qua dù đã sửa. `git ls-files -v` (chữ thẻ thường, hay `S`/`s`) liệt kê
    chúng; mỗi tệp như vậy là mục bẩn (`AU`/`SW`), kể cả khi chưa sửa ⇒ mã 8. Bỏ cờ trước khi đo.
  - Ghim (`RTX_META`): `head`, `tree` (`git rev-parse HEAD^{tree}`), `tree_clean`, `rustc` (`rustc -Vv`), `cargo`
    (`cargo -V`; cả hai chạy ở gốc repo nên là toolchain thật theo `rust-toolchain.toml`), `workload` (dưới) và `bin`
    (SHA-256 của tệp chạy ngay sau build).
  - `workload` (mục 3 của Codex pathb9rtx-r4): SHA-256 của mọi nguồn định nghĩa workload, lấy từ git, không danh sách
    viết tay: mọi tệp `git ls-files` khớp `crates/macon-engine/examples/frame_report*` hay nằm trong
    `examples/frame_report*/` (hôm nay: `frame_report.rs`, `frame_report/path_fixtures.rs` với hình H1-H3, cảnh miss và
    burst), cộng mọi tệp mà các tệp `.rs` đó nạp qua `#[path = "..."]` hay `include_bytes!`/`include_str!` (đệ quy;
    hôm nay: `term_grid_bench/workload.rs`, `tests/fonts/BeVietnamPro-Regular.ttf`). Băm = SHA-256 của các dòng
    `<đường dẫn> <SHA-256 của tệp>` theo thứ tự đường dẫn; tệp nguồn văn bản (`.rs`, `.wgsl`, `.toml`...,
    `provenance.TEXT_SUFFIXES`) băm sau khi đổi CRLF thành LF, tài nguyên nhị phân (phông, ảnh) băm nguyên byte (mục 4
    của Codex pathb9rtx-r5). Kiểm lại sau build và cuối lượt như mọi phần
    ghim; một byte đổi ở `path_fixtures.rs` khi chưa commit là cây bẩn (mã 8), đã commit giữa lượt là ghim đổi (mã 7).
  - Khi nào kiểm: trước build, sau build và cuối lượt; thước đo (`gauge`, mục 3.2) kiểm một lần TRƯỚC khi đo (mục 5
    của Codex pathb9rtx-r5: parser đòi `tree_clean=1` ở mọi lượt thật). Cây bẩn ⇒ mã 8 (cuối lượt kèm `RTX_END status=failed`); một
    phần ghim đổi trong lúc build ⇒ mã 2 (chưa ghi log), giữa lượt ⇒ mã 7; không đọc được HEAD, tree hay toolchain ⇒
    mã 2. SHA-256 của tệp chạy được kiểm lại trước MỖI lần chạy dùng GPU (kiểm adapter và 30 lần chạy); đổi ⇒ mã 9.
  - `build()` gọi `cargo build --release --locked` trực tiếp, với hạn riêng `BUILD_TIMEOUT` = 3600 s trong driver
    (mục 2 của Codex pathb9rtx-r5): quá hạn ⇒ dừng và xác minh cả cây tiến trình của cargo (như mọi tiến trình con,
    mục 3.3), mã 11. Bằng chứng binary đo tương ứng HEAD: cây sạch toàn bộ ở
    ba lần ghim, cùng HEAD/tree/toolchain trước và sau build, tệp chạy không đổi từ sau build tới lần chạy cuối. Các
    phần này nằm ở `RTX_META` và ở cuối dòng `VERDICT=` (`head= tree= workload= bin= toolchain=`, `toolchain` = SHA-256
    của `rustc -Vv` + `cargo -V`) [meta.head], [meta.pair]. Phạm vi: chỉ nguồn git theo dõi; cấu hình Cargo bị Git bỏ
    qua hay ngoài cây và biến môi trường của Cargo KHÔNG nằm trong bằng chứng (mục 7).
  - Không commit, checkout hay sửa tệp trong worktree khi lượt đang chạy. Xoá thư mục tạm chưa theo dõi (vd. `.fix*/`)
    trước khi đo.

Các lệnh dưới dùng chỗ giữ chỗ, thay bằng đường dẫn của máy đo (dạng MSYS, vd. `/x/...`):

- `<worktree>`: worktree của nhánh cần đo (HEAD sạch, mục 3.0);
- `<results>`: thư mục kết quả NGOÀI repo (mỗi lượt một thư mục con, driver không ghi đè);
- `<pm-tools>`: thư mục chứa `gpu-run.sh`;
- `<pm>`, `<gpu-logs>` (chỉ ở kịch bản kiểm tay mục 7): thư mục chứa `gpu.lock`, và thư mục gpu-run.sh ghi
  `gpu-<tên>.log`.

**CỔNG CHẤP NHẬN: không dùng BẤT KỲ số nào của kit (thước đo, P1, P2) trước khi kịch bản kiểm tay ở mục 7 qua đủ 7
bước (0-6), trên chính máy đo, ở đúng commit sẽ đo.** Hôm nay kịch bản CHƯA chạy, nên chưa số nào của kit được dùng. Số đo
trước khi bước 6 đạt không được "hợp thức hoá" sau: chạy bước 6 rồi đo lại, kể cả thước đo.

Parser cưỡng chế phần của bước 6 [tree.gate]: `--gauge`, `--run`, `--verdict` với log thật (`fake=0`) đòi
`--tree-check <tệp>`, tệp chứa đầu ra của hai lệnh ở bước 6. Thiếu hay sai một điều dưới ⇒ `PARSE_ERROR ... [tree.gate]`, mã
2, không in số nào:

- `TREE_META`: băm kit = kit của parser (đổi một tệp `.py` của kit là phải chạy lại bước 6); `platform=win32`; `head`
  (HEAD), `tree` (`HEAD^{tree}`), `host`, `os`, `python` trùng `RTX_META` của mọi log, kể cả thước đo (commit mới ⇒ chạy lại
  bước 6);
- đủ, đúng thứ tự, mọi dòng `TREE_CHECK <tên> ok` của `kitlib.TREE_CHECK_NAMES`, rồi `TREE_CHECK_ALL ok`;
- đúng một `LEFTOVER_ALL none mark=rtx-tree- left=0 unclear=0`, không dòng `LEFTOVER` nào khác;
- các giờ theo thứ tự: `TREE_META started` ≤ `TREE_CHECK_ALL ended` ≤ `LEFTOVER_ALL started` ≤ `LEFTOVER_ALL ended` ≤ giờ
  bắt đầu của mọi log, kể cả thước đo (tức cả hai lệnh của bước 6 xong trước mọi số đo).

SHA-256 của tệp này nằm ở cuối dòng `VERDICT=` (`tree_check=`). Điều parser KHÔNG cưỡng chế được: bước 0-5 (`session.sh`,
mục 3.5, hay người chạy đối chiếu và lưu đầu ra), và việc tệp không bị viết hay sửa tay (văn bản không có chữ ký). Log giả (`--allow-fake`) không cần
tệp này vì số của nó không bao giờ là kết quả.

### 3.1 Thử trọn quy trình bằng dữ liệu giả (không GPU, không khoá, ~2 phút)

```sh
cd <worktree>
D=<results>/pathb9-rtx-fake
python changes/WP-PATH-perf-rtx/run.py gauge --fake --out $D
python changes/WP-PATH-perf-rtx/run.py measure --fake --run P1 --out $D
python changes/WP-PATH-perf-rtx/run.py measure --fake --run P2 --out $D
python changes/WP-PATH-perf-rtx/parse.py --allow-fake --verdict $D/rtx-P1.log $D/rtx-P2.log --gauge $D/rtx-gauge.log
```

- Đúng là mọi dòng máy đọc in dạng `FAKE ...` (gồm `FAKE VERDICT: CHỈ_DỮ_LIỆU ...`) và mã thoát là 7 (hay 8). Không có
  dòng `VERDICT=`.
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
cd <worktree>
python changes/WP-PATH-perf-rtx/run.py gauge --out <results>/pathb9-rtx
python changes/WP-PATH-perf-rtx/parse.py --gauge <results>/pathb9-rtx/rtx-gauge.log --tree-check <results>/pathb9-rtx-manual/tree-check.txt
```

Thước đo chạy XONG trước cả hai lượt đo (mục 3.3): `--verdict` so giờ kết thúc của nó với giờ bắt đầu của P1 và P2, và
từ chối thước đo còn chạy, hay chạy sau, lúc một lượt bắt đầu [gauge.order] (mục 2 của Codex pathb9rtx-r9). Chạm nhau tới
micro giây được nhận. Chạy lại thước đo sau khi đã đo thì phải đo lại cả hai lượt.

Cần `GAUGE=PASS`. `FAIL` thì đóng thêm ứng dụng rồi chạy lại vào thư mục mới. Nếu vẫn `FAIL`, dừng: cách đo tải chưa
dùng được trên máy này, và kết luận là "chưa đủ dữ liệu".

Ngoài dải tải, parser kiểm thời lượng của từng lần chạy busy (`RTX_META seconds=`, dòng `BUSY ... elapsed_ns=`):

- thời lượng đặt đúng 10 s ở thước đo thật, không dung sai (đăng ký của kit, `kitlib.GAUGE_SECONDS`) [gauge.seconds];
- không quá hạn (`RUN_END timeout=0`) [gauge.timeout];
- thời gian thực tế: vòng bận của tiến trình con chạy từ S tới S + 0,5 s, và thời gian tường driver đo nằm giữa con số
  đó và S + 5 s [gauge.elapsed]. Đây là giới hạn hợp lệ của log, không phải tiêu chí nghiệm thu.

### 3.3 Hai lượt đo (GPU thật, mỗi lượt một lần `gpu-run.sh`)

```sh
export MACON_GPU_KEEP_TARGET=1   # P2 phải dùng lại tệp chạy của P1 (dưới)
export WGPU_BACKEND=vulkan       # P1, P2: đúng một tên; engine không lùi sang backend khác
bash <pm-tools>/gpu-run.sh <worktree> pathb9-rtx-p1 "python changes/WP-PATH-perf-rtx/run.py measure --run P1 --out <results>/pathb9-rtx" 5400
bash <pm-tools>/gpu-run.sh <worktree> pathb9-rtx-p2 "python changes/WP-PATH-perf-rtx/run.py measure --run P2 --out <results>/pathb9-rtx" 5400
unset MACON_GPU_KEEP_TARGET WGPU_BACKEND; rm -rf <worktree>/target-gpu
```

- Chạy P2 sau khi P1 xong, không cùng lúc. Nên nghỉ 5–10 phút giữa hai lượt để GPU nguội.
- `gpu-run.sh` lấy `gpu.lock` NGUYÊN TỬ (noclobber: tạo tệp độc quyền; khoá đang có thì chờ), ghi thẻ
  `gpu-<tên> HH:MM:SS pid=<pid>` (giờ lấy khoá, `pid` = `$$` của gpu-run.sh) làm nội dung tệp khoá, đặt
  `CARGO_TARGET_DIR=<worktree>/target-gpu` và `CARGO_BUILD_JOBS=2`, ghi `results/gpu-<tên>.log`, và khi thoát (kể cả bị
  ngắt) chỉ xoá khoá nếu nội dung vẫn là thẻ của nó, rồi xoá `target-gpu` (trừ khi có `MACON_GPU_KEEP_TARGET=1`). Nó xuất hai biến cho driver:
  `MACON_GPU_LOCK` (đường dẫn khoá) và `MACON_GPU_LOCK_TAG` (thẻ). Khoá có ⇒ chính là của lượt gpu-run.sh đang giữ; hai
  lượt không thể cùng giữ.
- Driver chỉ ĐỌC tệp khoá, không tạo, sửa hay xoá nó, và mọi phép kiểm khoá nằm ở `gpulock.py` (mục 1-3 của Codex
  pathb9rtx-r3). Mỗi lần kiểm xác minh ĐỦ, theo thứ tự (điều đầu tiên sai là lý do, mã trong ngoặc):

  | điều kiện | mã khi sai |
  |---|---|
  | tệp khoá có | `absent` |
  | nội dung (bỏ khoảng trắng cuối) = thẻ | `other` |
  | đọc được bảng tiến trình (`ps`) | `no_table` |
  | tiến trình `pid=` của thẻ còn sống | `dead` |
  | thấy driver trong bảng | `no_driver` |
  | tiến trình đó là tổ tiên của driver | `not_ancestor` |
  | dòng lệnh của nó là `[bash\|sh] .../gpu-run.sh <worktree> <tên lượt của thẻ>` | `not_gpu_run` |
  | đọc lại tệp khoá sau khi đọc bảng: vẫn đúng thẻ | `absent`/`other` |

- Điểm kiểm, theo thứ tự: `begin` (đầu lượt), `pre_adapter`/`post_adapter` (ngay trước và ngay sau lần kiểm adapter,
  tức sau build: khoá mất trong lúc build bị bắt TRƯỚC khi tạo tiến trình dùng GPU), `start` (trước vòng đầu), với mỗi
  lần chạy i của vòng r `pre_r<r>_<i>`/`post_r<r>_<i>` (ngay trước khi tạo tiến trình, ngay sau khi nó thoát),
  `round<r>` (sau vòng r) và `end`. Mọi tiến trình dùng GPU (kiểm adapter, 30 lần chạy `frame_report`) đi qua MỘT hàm,
  `Guard.with_gpu_lock`.
- **Giám sát trong lúc chạy** (mục 2 của Codex pathb9rtx-r4). Kiểm trước và sau một mình để lọt trường hợp khoá mất
  khi tiến trình GPU đang chạy: nó chạy tiếp tới khi thoát, trong khi một gpu-run.sh khác có thể đã lấy khoá. Nay driver
  chờ mỗi tiến trình dùng GPU theo từng lát ≤ 1 s (`gpulock.WATCH_PERIOD`) và giữa các lát đọc lại tệp khoá
  (`Guard.watch`, điểm kiểm `during_<lần chạy>`): tệp mất hay ghi thẻ khác ⇒ dừng cả cây tiến trình (`proctree`, dưới),
  thu hồi nó, ghi `LOCK_CHECK phase=during_...` và `RTX_END status=failed` (nếu log đã mở), mã 10. Giám sát chỉ đọc tệp
  khoá, không gọi `ps`: một gpu-run.sh khác chỉ chạy lệnh của nó sau khi TẠO tệp khoá nguyên tử, việc chỉ làm được khi
  tệp đã mất, nên mọi lượt khác cùng dùng GPU đều làm tệp mất hay đổi trước và bị thấy trong ≤ 1 s. Chủ khoá chết mà
  tệp còn (trap EXIT không chạy) thì không ai lấy được khoá; lần kiểm đủ ngay sau khi tiến trình thoát bắt nó (`dead`).
  Đọc `ps` mỗi giây sẽ thêm tải CPU vào chính vòng đo. Khi khoá mất thật, hai lượt có thể cùng dùng GPU tối đa ~1 s
  cộng thời gian dừng cây tiến trình. Thước đo (`gauge`) không chạy tiến trình nào dùng GPU và chạy ngoài khoá; `nvidia-smi` chỉ đọc
  bộ đếm của driver GPU, không vẽ, và chạy giữa hai điểm kiểm.
- Kiểm sai trước khi mở log (`begin`, `pre_adapter`, `post_adapter`) ⇒ mã 2, chưa ghi log. Sau đó ⇒ dòng
  `LOCK_CHECK phase=<điểm kiểm> tag=<nội dung tệp khoá>`, `RTX_END status=failed`, mã 5; thông báo có
  `điểm kiểm <điểm> [lock:<mã>]`. Dòng `LOCK_CHECK` của `start`, `round<r>`, `end` luôn được ghi (của `pre_`/`post_`
  chỉ khi sai). Parser kiểm lại các dòng này [lock.held] và, ở `--verdict`, khoảng `[started, ended]` của P1 và P2
  không chồng nhau [run.overlap]: hai driver chạy cùng lúc trong CÙNG một khoá (cùng thẻ) bị bắt ở đây, vì khoá của
  chúng còn nguyên. `started` lấy lúc bắt đầu `measure` (trước build và kiểm adapter), `started` và `ended` ghi tới
  micro giây; log cũ ghi tới giây được so thận trọng (mục 6 của Codex pathb9rtx-r3).
- Không gian pid (mục 5 của Codex pathb9rtx-r3): trên Windows, `$$` của gpu-run.sh (pid trong thẻ) và cột PID/PPID
  của `ps -e -f`, `ps -e -l` (MSYS) là pid MSYS; `os.getpid()` của Python là pid Windows (cột WINPID của `ps -e -l`).
  Driver đổi pid Windows của nó sang pid MSYS (`gpulock.msys_pid`), rồi đi chuỗi PPID và đọc dòng lệnh ở `ps -e -f`.
  Trên POSIX chỉ có một không gian (`ps -A -ww -o pid=,ppid=,args=`).
- **Dòng lệnh của tiến trình in ra log được che** (`sysquery.brief`, danh sách cho phép): chỉ còn tên shell, Python, `timeout`,
  tên tệp `.py`/`.sh`/`.exe` không kèm thư mục, dấu của lần kiểm và tên lượt; mọi phần khác thành `*`. Áp dụng cho `LOCK_STATUS
  chain`, lý do `not_gpu_run`, `LEFTOVER ... cmd=` và thông báo dòng sai dạng của truy vấn. Phép kiểm dùng dòng lệnh gốc.
  KHÔNG che: đường dẫn của chính lượt đo (`argv=`, `target_dir=`, `host=` trong log thô, đường dẫn khoá): xem log trước khi
  gửi ra ngoài.
- **Thu hồi cả cây tiến trình** (mục 1, 2 của Codex pathb9rtx-r6; `proctree.py`, chi tiết ở docstring của nó). Cơ chế
  cũ (r5: chụp bảng tiến trình, liệt kê pid của cây, dừng và kiểm theo TỪNG pid) đã bị bỏ hẳn vì sai về cấu trúc: tiến
  trình trung gian đã thoát làm mất dấu hậu duệ của nó (Codex tái hiện cây `10 → 11 → 12`, 11 đã thoát: chỉ thấy
  `{10}`), và dừng theo pid đã chụp có thể trúng một tiến trình khác đã dùng lại pid đó trên máy. Nay MỌI tiến trình
  con của driver (lần chạy đo, build, kiểm adapter, tiến trình bận và `busy` của thước đo, `fake_frame_report.py`) được
  tạo qua `run.spawn` → `proctree.start` thành một `ProcessTree` do hệ điều hành giữ, và MỌI đường kết thúc nó (xong,
  quá hạn, khoá mất, Ctrl+C, lỗi, build quá hạn) đi qua `ProcessTree.stop_and_verify(REAP_TIMEOUT)`:
  - Windows: Job Object có `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, tạo TRƯỚC tiến trình con. Tiến trình con được tạo treo
    (`CREATE_SUSPENDED`), gán vào job (`AssignProcessToJobObject`) rồi mới chạy tiếp (`ResumeThread`): không có lúc nào
    nó chạy, hay tạo cháu, ngoài job. Không dùng `CREATE_BREAKAWAY_FROM_JOB` cho tiến trình con: cờ đó chỉ để thoát job
    của chính driver và không đóng được cửa sổ "con tạo cháu trước khi vào job"; job không có `BREAKAWAY_OK` nên hậu
    duệ không tự ra được. Gán hay chạy tiếp lỗi ⇒ tiến trình còn treo bị dừng, job đóng, mã 6: không chạy tiến trình
    con ngoài job. Dừng = `TerminateJobObject`; xác minh = `ActiveProcesses` (`QueryInformationJobObject`,
    `JobObjectBasicAccountingInformation`) bằng 0, thăm dò tối đa `REAP_TIMEOUT` = 30 s; còn > 0 ⇒ mã 6 nêu số tiến
    trình sót. Handle job đóng sau cùng; driver chết giữa chừng thì Windows đóng handle và dừng cả cây.
  - POSIX: mỗi tiến trình con chạy trong phiên và nhóm riêng (`start_new_session`); hậu duệ thừa hưởng nhóm, kể cả khi
    cha trung gian đã thoát. Dừng = `killpg(pgid, SIGKILL)`, CHỈ khi gốc chưa được thu hồi. Bất biến: gốc còn (dù là
    zombie) thì nhóm còn, và POSIX không dùng lại pgid của nhóm còn sống, nên killpg không thể trúng tiến trình khác;
    driver chờ gốc thoát bằng `waitid(WNOWAIT)` (không thu hồi) và chỉ thu hồi nó SAU killpg. Xác minh = nhóm trống
    (`killpg(pgid, 0)` báo ESRCH, hay không còn thành viên không zombie ở `ps -A -o pgid=,stat=`), thăm dò tối đa 30 s;
    còn ⇒ mã 6 nêu số tiến trình sót.
  - Mã thoát của công cụ dừng không được tin: công cụ lỗi mà cây đã trống ⇒ xong; công cụ báo xong mà cây còn ⇒ mã 6,
    thông báo kèm lỗi của công cụ. Không đếm được ⇒ không xác minh được ⇒ mã 6. Đường thường cũng dừng và xác minh
    cây: hậu duệ còn sống sau khi gốc thoát bị dừng, không thành tải ngoài của lần chạy sau.
  - **Giới hạn còn lại.** (1) POSIX: hậu duệ tự ra phiên hay nhóm riêng (`setsid`, `setpgid`) nằm NGOÀI khả năng của
    killpg: không bị dừng, không bị đếm, không bị báo (`test_proctree` ghi lại giới hạn này bằng một test). Job Object
    trên Windows không có giới hạn này. `frame_report`, cargo/rustc và các tiến trình Python của kit không tự ra nhóm.
    (2) Nhánh Windows (Job Object qua ctypes) CHƯA chạy trên Windows thật: trên home1 chỉ logic của nó được test với
    `JobApi` giả; kịch bản mục 7 bước 6 là lần chạy đầu, chưa chạy (cần chủ dự án cho phép dùng máy dev). (3) Lệnh phụ
    ngắn (`git`, `rustc -Vv`, `cargo -V`, `nvidia-smi`, `ps`, `powercfg`, `tasklist`, qua `subprocess.run` có hạn)
    không đi qua `ProcessTree`: quá hạn thì chỉ chính tiến trình đó bị dừng. (4) Ctrl+C đến khi chính
    `subprocess.Popen` của Python đang tạo tiến trình (hệ điều hành đã tạo, `Popen` chưa trả về): driver chưa có handle
    của tiến trình nên không dừng được nó (Windows: nó còn treo, chưa chạy lệnh nào).
  - **Một khung vòng đời** (mục 3 của Codex pathb9rtx-r9, mục 1 của r10). MỌI chỗ tạo cây (lần chạy, build, kiểm adapter,
    tiến trình bận của thước đo) là `spawn(argv, trees)` trong thân của `with run.child_scope(...) as trees`:
    `ProcessTree` tự ghi mình vào `trees` trước khi tạo tiến trình, và `child_scope.__exit__` dừng, xác minh, thu hồi mọi
    cây đã ghi trên MỌI đường ra khỏi thân (xong, lỗi, `Stop`, Ctrl+C ở bất kỳ dòng nào); không chỗ gọi nào tự thu hồi
    sau khối của nó. Ctrl+C đến trong lúc thu hồi được ghi lại, việc thu hồi chạy lại tới khi xong rồi mới ném
    KeyboardInterrupt; Ctrl+C trúng đúng lúc vào `__exit__` thì lưới cuối của `run.main` (`close_scopes`) thu hồi mọi phạm
    vi chưa đóng (không ghi `RTX_END`: parser từ chối log thiếu nó). Còn lại: giới hạn (4) ở trên, và hai Ctrl+C liên
    tiếp mà cái đầu trúng lúc vào `__exit__`, cái sau trúng vài dòng của lưới cuối trước khi nó bắt đầu dừng cây.
  - **An toàn lỗi của khởi tạo và đường dọn** (mục 1-3 của Codex pathb9rtx-r7). Mọi bước từ `Popen` (tạo, gán vào cây,
    chạy tiếp, tạo từng luồng đọc ống và luồng chờ gốc) nằm trong MỘT khối bảo vệ của `ProcessTree`; lỗi ở bất kỳ bước
    nào ⇒ hoàn tác (`_undo_all`): dừng cây và gốc qua handle, thu hồi gốc, xác minh cây trống bằng cùng thước của
    `stop_and_verify` (hạn 30 s), đóng ống chưa giao cho luồng đọc, đóng handle; rồi ném `TreeError` (mã 6) nêu lỗi
    gốc, kết quả hoàn tác ("hoàn tác xong" CHỈ khi đã xác minh; "hoàn tác KHÔNG xong" kèm từng mục còn sót) và MỌI lỗi
    dọn. Không đường dọn nào nuốt lỗi rồi tuyên bố "đã dừng". Handle job chỉ bị bỏ SAU khi `CloseHandle` thành công;
    đóng lỗi ⇒ handle vẫn được giữ và lỗi LUÔN được báo (một mục còn sót, kể cả khi cây đã trống). Trạng thái cuối của
    từng bước khi nó lỗi: bảng dưới.

**Truy vấn trạng thái bằng lệnh ngoài** (yêu cầu của chủ dự án ở PR #203 trước khi nhận bằng chứng bước 6). Lớp lỗi: lệnh
hỏi bị lỗi mà đầu ra rỗng bị đọc thành "0 tiến trình" hay "đã chết". Mọi chỗ hỏi trạng thái tiến trình hay GPU đi qua
`sysquery.ask`, hàm ném `QueryError` khi lệnh không chạy được, quá hạn, mã khác 0, có stderr, stdout rỗng, hay stdout
không kết thúc bằng xuống dòng. Bảng tiến trình còn phải có dấu hiệu dương (cột 3). Khoá GPU được đọc bằng tệp
(`gpulock.read_lock`, lỗi đọc ⇒ `absent` ⇒ từ chối), không bằng lệnh ngoài; chỉ chủ khoá được hỏi bằng `ps`.

| chỗ hỏi | lệnh | dấu hiệu dương, ngoài `ask` | trước khi sửa, truy vấn lỗi thành | nay |
|---|---|---|---|---|
| `test_proctree.pid_alive` (Windows) | PowerShell `Get-CimInstance` | dòng cuối `RTX_QUERY_OK n=` khớp số dòng; có tiến trình đang hỏi | "đã chết" | `QueryError` ⇒ `TREE_CHECK` sai |
| `test_proctree.pid_alive` (POSIX) | `ps` | mọi dòng đúng dạng; có tiến trình đang hỏi | "đã chết" | `QueryError` |
| `pid_alive`, `read_pids` khi không có pid của cháu | không | không | "đã chết" (kiểm đạt dù cháu chưa từng được tạo) | lỗi; chỉ ca `CREATE_BREAKAWAY_FROM_JOB` nhận cháu bị từ chối |
| `test_proctree.marked_pids` | `ps` | như trên | "không còn tiến trình" | `QueryError` |
| lệnh tay của bước 5, 6 (mục 7) | PowerShell | như `pid_alive`; tiến trình có thể là Python mà không đọc được dòng lệnh ⇒ không rõ; in `LEFTOVER_ALL` kèm số đếm | không in dòng nào = đạt | `sysquery.py tree\|fake`, mã 2 |
| `GroupApi.group_size` | `ps` | mọi dòng đúng dạng; có nhóm của driver | stdout rỗng, mã 0 ⇒ 0 tiến trình; mã khác 0 ⇒ không đếm được | `TreeError` ⇒ không xác minh được, mã 6 |
| `run.others` | `tasklist` | mọi dòng 5 trường; có driver | stdout rỗng hay lạ, mã 0 ⇒ 0 tiến trình build khác | mã 2 |
| `gpulock.process_table`, `ps_pid` | `ps` | có dòng đúng dạng; thiếu driver ⇒ `no_driver` | từ chối, nhưng có thể sai lý do (`dead`) | từ chối, `no_table` |
| `run.nvsmi` | `nvidia-smi` | mỗi dòng đủ trường | đầu ra rỗng hay thông báo ⇒ `ok=1` | `ok=0` (chỉ để tham khảo) |
| `run.power_plan` | `powercfg` | không | `-` | `-` (chỉ để tham khảo) |

`provenance._run` (`git`, `rustc`, `cargo`) hỏi cây làm việc và toolchain, không hỏi tiến trình hay GPU; lỗi, mã khác 0,
hay mã 0 kèm stderr (vd. `git status` cảnh báo thư mục không đọc được: danh sách có thể thiếu) ⇒ None ⇒ lượt bị từ chối, cảnh
báo được in lại ra stderr. Giới hạn: bảng `ps`/`tasklist` cụt đúng ở ranh giới dòng, mã 0, mà vẫn có dòng của tiến trình đang hỏi thì
không phân biệt được với bảng đủ.

**Bảng trạng thái của vòng đời cây.** Cột 2 là tên điểm lỗi trong `test_proctree.py`: test tự sinh điểm lỗi từ vết của
bản giả, chèn lỗi từng điểm và MỌI cặp điểm, kiểm bất biến trên thế giới giả độc lập, và kiểm rằng mọi tên ở cột 2 đều đã
được chèn lỗi (số điểm tự sinh không ít hơn số điểm khai báo). Điểm của luồng phụ (đọc ống, chờ gốc) được chèn trong
vòng đời có `communicate`: từng điểm, từng cặp, và từng điểm kèm mỗi điểm của phần dừng; bất biến "không nuốt lỗi": mọi
lỗi đã chèn đến được người gọi `communicate`. "Hoàn tác" như trên; "giữ" = handle không bị bỏ.

**Quy tắc nguồn "không nuốt lỗi"** (mục 1 của Codex pathb9rtx-r8; r7 `_refuse`, r8 `_drain`/`_wait_exit` cùng một lớp
lỗi: nuốt lỗi rồi biến thành kết quả bình thường). `test_proctree.SwallowRuleTest` đọc AST của `proctree.py` (mọi khối
`except`) và `run.py` (khối `except` của mọi `try` có thao tác cây tiến trình): mỗi khối phải ném (hay gọi hàm luôn ném:
`give_up`, `lock_lost`), hoặc ghi lỗi vào một nơi được tổng hợp và đưa về người gọi (`tool`, `left`, `cleanup`,
`ProcessTree._fail`) và dùng lỗi đã bắt. `pass`, `continue`, gán giá trị mặc định mà không ghi lỗi là vi phạm. Danh sách
trắng có 4 mục, mỗi mục một lý do (`SWALLOW_ALLOWED`: ESRCH và EPERM của `killpg(pgid, 0)` là câu trả lời về nhóm, hết
một lát chờ của `wait_watched`, quá hạn của `run_child` được ghi vào kết quả); test đếm đúng 4 và tự kiểm bằng đột biến
(chèn `except OSError: pass` ⇒ đỏ).

**Quy tắc nguồn "một khung vòng đời"** (Codex pathb9rtx-r10; r9 `spawn` trước `try`, r10 `cmd_gauge` thu hồi sau
`except` cùng một lớp lỗi: chỗ tạo tiến trình không đi qua khung). `test_proctree.LifecycleRuleTest` đọc AST của `run.py`,
`proctree.py`, `provenance.py`, `gpulock.py` và xếp mọi chỗ tạo tiến trình (`subprocess.*`, `os.system`/`fork`/`exec*`...,
`spawn`, `T.start`, `ProcessTree`) vào đúng một loại: 4 chỗ là `spawn(argv, X)` trong `with child_scope(...) as X`; 3 chỗ
là chính khung (`FRAME_SITES`); 2 hàm lệnh phụ (`AUX_SITES`: `sysquery.ask`, `provenance._run`) dùng `subprocess.run` có
`timeout=`, và mỗi lời gọi chúng phải nêu tên lệnh là hằng trong danh sách của tệp gọi (`AUX_COMMANDS`). Khác đi, hay danh
sách thừa/thiếu mục ⇒ đỏ.

| bước | điểm lỗi | bước này lỗi ⇒ tiến trình | handle job (Windows) | báo, mã |
|---|---|---|---|---|
| spawn: tạo job | `create` | chưa tạo | chưa có | `TreeError` ⇒ mã 6 |
| spawn: đặt KILL_ON_JOB_CLOSE | `set_limit_flags` | chưa tạo | đóng; đóng lỗi ⇒ giữ | `TreeError` nêu cả lỗi đóng ⇒ mã 6 |
| spawn: tạo tiến trình | `Popen` | chưa tạo | đóng; đóng lỗi ⇒ giữ | lỗi gốc ném lại; đóng lỗi ⇒ `TreeError` nêu cả hai, mã 6 |
| attach: gán vào job | `assign` | còn treo NGOÀI job, không bao giờ chạy tiếp; hoàn tác dừng nó qua handle | đóng; lỗi ⇒ giữ | `TreeError` "hoàn tác xong" hay "hoàn tác KHÔNG xong" + mục còn sót + lỗi dọn ⇒ mã 6 |
| attach: chạy tiếp | `snapshot`, `thread_first`, `open_thread`, `resume`, `thread_next` | trong job, có thể đã chạy; hoàn tác | đóng; lỗi ⇒ giữ | như trên; `Thread32First`/`Thread32Next` trả 0 là hết danh sách CHỈ khi mã lỗi là `ERROR_NO_MORE_FILES` (18), mã khác là lỗi, kể cả khi đã chạy tiếp một luồng (mục 2 của Codex pathb9rtx-r10) |
| attach: đóng handle luồng, handle snapshot (cùng hàm đóng có kiểm `JobApi.close` như handle job) | `close_thread`, `close_snapshot` | trong job, có thể đã chạy; hoàn tác | đóng; lỗi ⇒ giữ | như trên, nêu MỌI lỗi của bước (chạy tiếp và đóng); handle đóng lỗi mở tới khi driver thoát (mã 6 dừng lượt) |
| start_threads: luồng stdout, stderr, chờ gốc | `Thread.start` (lần 1-3) | ĐANG CHẠY, có thể đã có cháu; hoàn tác dừng cả cây | đóng; lỗi ⇒ giữ | như trên |
| run: luồng đọc ống (nền) | `read_stdout`, `read_stderr` | không đổi; lỗi được ghi (`ProcessTree._fail`), ống vẫn được đóng; KHÔNG giả đầu ra bằng `b""` | giữ tới close | `communicate` ném `TreeError` nêu MỌI lỗi của luồng phụ (`errors`), cả khi quá hạn; người gọi dừng và thu hồi cây rồi ném tiếp (log không có `RUN_END`) |
| run: luồng chờ gốc (nền) | `waitid` (POSIX; Windows: wait ở luồng nền) | không đổi; lỗi được ghi như trên | giữ tới close | như trên; chỉ bỏ qua khi gốc ĐÃ được xác nhận thoát bằng đường khác (`stop_and_verify` đã thu hồi gốc: `returncode` có giá trị); stop vẫn dừng và xác minh cả cây |
| stop: dừng cây | `terminate` (Windows), `killpg` (POSIX) | có thể còn | giữ tới close | lỗi gom vào "công cụ dừng"; cây xác minh trống ⇒ xong (không tin mã của công cụ); còn ⇒ mã 6 kèm lỗi |
| stop (chỉ hoàn tác): dừng gốc qua handle | `kill_root` | gốc có thể còn (vd. treo ngoài job) | giữ tới close | như trên |
| verify: thu hồi gốc | `wait` | chưa xác minh được gốc đã thoát | giữ tới close | một mục còn sót kèm lỗi ⇒ mã 6; cây trống mà luồng đọc ống hay chờ gốc chưa kết thúc trong phần còn lại của hạn (một tiến trình ngoài cây còn giữ ống) ⇒ cũng là một mục còn sót, nêu tên luồng |
| verify: đếm cây | `active_processes` (Windows), `group_size` (POSIX) | không đổi; thăm dò lại tới hạn; mỗi lần đếm nhận thời gian CÒN LẠI của hạn (POSIX: `ps` có hạn `min(còn lại, 30 s)`), nên dừng + chờ + đếm không vượt hạn đã khai báo | giữ tới close | lần sau đếm được 0 ⇒ xong; tới hạn chưa đếm được ⇒ mục còn sót kèm lỗi ⇒ mã 6 |
| close: đóng handle | `close` | không đổi | GIỮ (chỉ bỏ sau khi đóng thành công); gọi lại `stop_and_verify` ⇒ CHỈ thử đóng lại (không dừng lại cây) | LUÔN là một mục còn sót, kể cả khi cây đã trống ⇒ mã 6; đóng lại được ⇒ kết quả cập nhật (không còn mục này); handle đã đóng ⇒ gọi lại trả đúng kết quả cũ |

Một phạm vi có nhiều cây (tiến trình bận của thước đo): cây này ném ngoại lệ khi dừng thì ngoại lệ thành một mục còn sót (mã 6)
và các cây sau VẪN được dừng và xác minh (`run.stop_all`).

- `--fake` không có `MACON_GPU_LOCK_TAG` thì chạy ngoài khoá (`lock_tag=-`). Có thẻ thì kiểm khoá y như lượt thật.
- **Hai lượt đo CÙNG một tệp chạy.** Parser đòi `bin` (SHA-256 của tệp chạy) của P1 và P2 trùng nhau [meta.pair]. link.exe của
  MSVC ghi giờ và GUID vào tệp chạy, nên build lại từ đầu cho SHA khác dù cùng nguồn. Vì vậy đặt `MACON_GPU_KEEP_TARGET=1` cho cả
  hai lượt: gpu-run.sh giữ `target-gpu`, P2 vẫn gọi `cargo build` nhưng cargo thấy mọi thứ còn mới nên không biên dịch hay liên
  kết lại. Giữa hai lượt không sửa hay `touch` tệp nguồn, không đổi toolchain hay biến môi trường của cargo. `target-gpu` không có
  trong `.gitignore`: cây vẫn sạch với driver nhờ miễn trừ `CARGO_TARGET_DIR` (mục 3.0), nhưng `git status` chạy tay thì thấy
  nó. Tự xoá sau P2; cần khoảng 4 GB đĩa trống. Build nằm NGOÀI ảnh chụp tải.
- Thời gian dự kiến cho mỗi lượt (ước lượng, chưa đo trên máy này):
  - build release `frame_report` với 2 job: ~5–15 phút (chỉ P1);
  - 5 vòng × 3 cấu hình × (`path` 60 khung + `path-gpu` 4 cảnh × 213 khung): ~5–20 phút.
  - Timeout 5400 s là để dư. Gặp `GPU_EXIT=124` nghĩa là quá hạn: xem log.
- Lượt 1 có thể in tên RTX khác "RTX 5060" (ví dụ "NVIDIA GeForce RTX 5060 Laptop GPU"). Tên chỉ cần CHỨA chuỗi
  `--expect-adapter` (mặc định `RTX 5060`).

Driver in dòng cuối `RTX_LOG path=... sha256=... status=ok|refused|failed`. Mã thoát của driver:

| mã | nghĩa |
|---|---|
| 0 | xong |
| 2 | điều kiện chạy sai: không Windows, khoá sai trước khi mở log (mục 3.3: kể cả khoá mất trong lúc build hay lúc kiểm adapter), HEAD/tree/toolchain/nguồn đổi trong lúc build hay không đọc được, thư mục miễn trừ sai, build lỗi, log đã có |
| 3 | adapter bị TỪ CHỐI: tên do bộ vẽ báo là adapter phần mềm (WARP/llvmpipe/lavapipe) hay không chứa `RTX 5060`, chạy với `--software`, hay dòng config tuyên bố điều bộ vẽ không cho biết (backend khác `unverified`, trường của một lần chọn adapter riêng), hay đầu ra sai cấu trúc (không đúng một dòng config, trường lặp, `mode`/`msaa` khác lệnh, thiếu `PATHG done` ở cuối). Tên adapter in trong log ở khối `ADAPTER_CHECK` và dòng `REFUSED` |
| 4 | một lần chạy `frame_report` lỗi hay quá hạn |
| 5 | một lần kiểm khoá sau khi mở log thất bại (mục 3.3: khoá mất, đổi, chủ khoá chết hay không còn là gpu-run.sh tổ tiên...; `LOCK_CHECK` của lần kiểm đó, thông báo có `[lock:<mã>]`) |
| 6 | không thu hồi được một tiến trình con HAY MỘT HẬU DUỆ của nó sau khi dừng cây, trên MỌI đường thoát (xong, quá hạn, khoá mất, Ctrl+C, lỗi tạo tiến trình bận, build quá hạn), hay không tạo được tiến trình con trong cây có bảo đảm (Windows: tạo job, gán vào job hay chạy tiếp lỗi; mọi hệ: tạo luồng đọc ống hay luồng chờ lỗi; tiến trình con đã tạo bị hoàn tác, thông báo nêu "hoàn tác xong" hay "hoàn tác KHÔNG xong" kèm mục còn sót và lỗi dọn; bảng trạng thái mục 3.3), hay không đóng được handle job: sau khi dừng cây (Windows `TerminateJobObject`, POSIX `killpg`), driver chờ tối đa 30 s (`REAP_TIMEOUT`, mục 3.3) tới khi cây trống (Windows `ActiveProcesses` = 0, POSIX nhóm trống); còn tiến trình (hay không đếm được) thì dừng lượt, thông báo nêu cây và số tiến trình còn sót, lỗi của công cụ dừng và lỗi gốc nếu đang thoát vì lỗi. Kiểm và dừng tiến trình còn sót bằng tay trước lượt sau |
| 7 | HEAD, tree, toolchain hay SHA-256 nguồn đổi giữa lượt (mục 3.0) |
| 8 | cây làm việc không sạch (mục 3.0) trước build, sau build, cuối lượt hay trước thước đo; thông báo nêu ≤ 20 mục bẩn đầu (`XY đường dẫn` của `git status`) |
| 9 | SHA-256 của tệp chạy đo đổi trước một lần chạy dùng GPU (mục 3.0) |
| 10 | khoá mất hay đổi chủ TRONG lúc một tiến trình dùng GPU đang chạy (mục 3.3, giám sát): driver đã dừng và thu hồi cây tiến trình đó; `LOCK_CHECK phase=during_<lần chạy>` nếu log đã mở, thông báo có `[lock:absent]` hay `[lock:other]` |
| 11 | build quá `BUILD_TIMEOUT` = 3600 s (mục 3.0): cây tiến trình của cargo đã được dừng và xác minh (không được ⇒ mã 6); chưa ghi log |

Cờ thời gian (`--child-timeout`, `--seconds`, `--fake-sleep`) phải là số hữu hạn, > 0 (`--fake-sleep` ≥ 0), ≤ 86 400 s
(`run.MAX_SECONDS`: số quá lớn làm các hàm chờ của hệ điều hành tràn); `nan`, `inf`, `0`, số âm, số lớn hơn ⇒ argparse từ chối, mã 2 (mục 6 của Codex pathb9rtx-r5: `nan` làm phép so hạn chờ luôn sai).

### 3.4 Kết luận

```sh
cd <worktree>
R=<results>/pathb9-rtx
T=<results>/pathb9-rtx-manual/tree-check.txt   # đầu ra của bước 6 (cổng chấp nhận, cuối mục 3.0)
python changes/WP-PATH-perf-rtx/parse.py --run $R/rtx-P1.log --tree-check $T
python changes/WP-PATH-perf-rtx/parse.py --run $R/rtx-P2.log --tree-check $T
python changes/WP-PATH-perf-rtx/parse.py --verdict $R/rtx-P1.log $R/rtx-P2.log --gauge $R/rtx-gauge.log --tree-check $T
```

Mã thoát và dòng cần đọc:

- **0**: log hợp lệ. Đọc dòng `VERDICT=...` (kết luận của `gpu_chart_10k`, mục 1), các dòng `RTX_VERDICT`
  (tình trạng số liệu của bốn hàng ở hai lượt) và `RTX_DATA` (số). Dòng VERDICT kết thúc bằng định danh GPU của cặp
  lượt: `adapter=<tên do bộ vẽ báo> identity=renderer_name backend=unverified burst_identity=none`, rồi bằng chứng
  binary đo là của HEAD sạch: `head=<HEAD> tree=<HEAD^{tree}> workload=<SHA-256 workload> bin=<SHA-256 tệp chạy>
  toolchain=<SHA-256 của rustc -Vv + cargo -V>` (cùng ở hai lượt, mục 3.0), và `tree_check=<SHA-256 của bằng chứng bước 6>`. Hai lượt
  luôn in theo nhãn P1, P2, không theo thứ tự đối số. Báo cáo ghi nguyên như vậy: tên adapter là tên do bộ vẽ báo, backend không xác
  minh, phần burst không có định danh (mục 7).
- **1**: có ô D (số tất định lệch giữa các vòng). Khoá bị ảnh hưởng có `det=1`, hàng là `THIẾU_VÒNG`; báo kèm các dòng
  `PATH_DETERMINISTIC_DIFF`.
- **2**: log bị từ chối (`PARSE_ERROR ... [mã ô]`). Lượt đó không dùng. Chạy lại lượt mới vào thư mục mới, không sửa log.
  Riêng [tree.gate]: chưa có bằng chứng bước 6 hợp lệ (cổng chấp nhận); đo trước khi bước 6 đạt thì phải đo lại.

Báo cáo ghi số liệu là số liệu, không suy ra ĐẠT hay KHÔNG ĐẠT từ đầu ra của parser. Riêng `gpu_chart_10k` có tiêu chí đăng ký
(mục 1.1): parser kết luận theo đúng quy tắc của 7.1.

Báo cáo ghi nguyên văn đầu ra của `--verdict`, kèm `gpu-pathb9-rtx-p1.log` và `gpu-pathb9-rtx-p2.log` của `gpu-run.sh`.

### 3.5 Cả buổi bằng một lệnh (`session.sh`)

Người dùng tự chạy trong Git Bash, khi máy đạt mục 3.0 và ĐÃ ĐÓNG mọi phiên `claude` (mục 7: `ps -e -f` có thể sập khi đọc
dòng lệnh của chúng ⇒ `no_table`):

```sh
bash <worktree>/changes/WP-PATH-perf-rtx/session.sh <worktree> <results> <pm-tools>/gpu-run.sh <gpu-logs>
```

- Thứ tự: bước 0-6 của kịch bản kiểm (mục 7) → thước đo → P1 → nghỉ 5 phút → P2 → `--verdict`. Mỗi lượt được parser đọc ngay
  sau khi xong. Cả buổi ở cùng một commit, nên đủ cổng chấp nhận (cuối mục 3.0) mà không chạy tay kịch bản trước.
- Mỗi bước kiểm in `ĐẠT bước <k>` hay `KHÔNG ĐẠT bước <k>`, theo đúng tiêu chí ghi ở mục 7:

  | bước | script tự kiểm |
  |---|---|
  | 0 | `git status` rỗng (trước khi tạo thư mục kết quả; bẩn ⇒ mã 2). Cùng lúc, sai cũng là mã 2: ổ chứa worktree còn ≥ 4 GiB, chưa có `target-gpu`, gpu-run.sh có `MACON_GPU_KEEP_TARGET` |
  | 1 | mã 2; `ps_pid` là số; có dòng `chain`; `code=absent` hay `code=other` |
  | 2 | `GPU_EXIT=0`; `code=ok`; `ps_pid` là số; đúng một dòng `chain` của gpu-run.sh với tên lượt |
  | 3 | `GPU_EXIT=0`; `tree_clean`, `head`, `tree`, `workload`, `rustc`, `cargo`, `lock_tag`; đúng 7 `LOCK_CHECK` đúng thứ tự; `RTX_END status=ok`; parser in `FAKE`, mã 7 hay 8 |
  | 4 | ba lần mã 8 với đúng mục bẩn (`??`, `??`, `SW`), không tệp nào được ghi; sau đó cờ đã bỏ, cây sạch lại |
  | 5 | xoá khoá khi tiến trình giả đang chạy ⇒ lượt giả kết thúc trong ≤ 10 s ("vài giây" của mục 7), `GPU_EXIT=10`, `RTX_STOP code=10`, `during_adapter` hay `during_r0_0` với `[lock:absent]` hay `[lock:other]`, `LEFTOVER_ALL none` |
  | 6 | hai lệnh mã 0; parser kiểm lại từng dòng của `tree-check.txt` [tree.gate] |

- **P2 dùng tệp chạy của P1** (mục 3.3): script đặt `MACON_GPU_KEEP_TARGET=1` từ P1, và ngay trước P2 kiểm tệp chạy trong
  `target-gpu` còn đúng SHA-256 `bin` của log P1 (sai ⇒ dừng, không đo P2 vô ích). Nó tự xoá `<worktree>/target-gpu` sau P2 và trên mọi
  đường ra từ P1 trở đi; `target-gpu` có từ trước buổi đo thì script từ chối chạy (mã 2), không xoá.
- Script đặt `WGPU_BACKEND=vulkan` cho cả P1 và P2 (đè giá trị người gọi đang đặt).
- gpu-run.sh dọn dẹp lỗi (mã khác 0) mà log có `GPU_EXIT=0` ⇒ chỉ cảnh báo, lượt vẫn dùng.
- **Bước 5 tự động.** Script chạy gpu-run.sh ở nền với lượt giả ngủ 30 s, chờ (≤ 120 s) tới khi khoá là của lượt đó VÀ
  `sysquery.py fake` thấy tiến trình giả, rồi mới xoá khoá. Khoá chỉ bị xoá khi nội dung ghi đúng tên lượt (có giờ của buổi) và đúng
  pid của gpu-run.sh mà script vừa tạo, đọc ngay trước khi xoá. Có tiến trình giả từ trước ⇒ KHÔNG ĐẠT, không đụng tới nó.
- **Khoá đang do lượt khác giữ thì dừng**: trước mỗi lần gọi gpu-run.sh, tệp khoá đã có ⇒ mã 1, không chờ, không xoá. Lượt khác lấy
  khoá đúng giữa phép kiểm này và gpu-run.sh thì gpu-run.sh chờ (ở bước 5: dừng sau 120 s). Đường dẫn khoá đọc từ dòng
  `export MACON_GPU_LOCK=` của gpu-run.sh; không đọc được ⇒ mã 2.
- **Hoàn tác** trên mọi đường ra, kể cả Ctrl+C: xoá tệp thử và bỏ cờ `skip-worktree` của bước 4 (chỉ khi chính script đã đặt); báo
  lượt gpu-run.sh đang chạy (bước 2, 3, 5, P1, P2: luôn chạy ở nền) dừng, xoá khoá nếu là của nó, chờ nó thoát; xoá `target-gpu` của
  buổi. Driver thấy mất khoá thì tự dừng sau vài giây. Ngoại lệ: Ctrl+C lúc P1 đang BUILD thì phải chờ build xong (khoảng 5-15 phút;
  driver chỉ kiểm khoá sau build). Đóng cửa sổ Git Bash: gpu-run.sh thoát ngay và trả khoá, driver tự dừng vài giây sau.
- **Bị dừng cứng** (mất điện, đóng tiến trình bash bằng Task Manager) thì không hoàn tác được. Kiểm bằng tay:
  - `git status` và `git ls-files -v Cargo.lock` (phải là `H`);
  - `<worktree>/target-gpu` còn thì xoá;
  - khoá mồ côi: `cat` tệp khoá, lấy số ở `pid=`, chạy `ps -p <số>` trong Git Bash. Không có dòng nào (hay dòng đó không phải `bash`) thì
    không ai giữ khoá: xoá tệp khoá. Còn `bash` thì có thể lượt đó đang chạy: không xoá.
- Trong buổi đo, không chạy `verify-engine-wt.sh`: nó ghi và xoá tệp khoá mà không xét chủ.
- Bước nào lỗi thì dừng ngay, mã 1 (`DỪNG: ...`), kể cả thước đo `FAIL` và parser mã 1 (số tất định lệch). Đối số sai hay cây
  bẩn: mã 2, chưa chạy gì. Script không đụng tiến trình, khoá hay tệp nào không do nó tạo, không chạy ca hết bộ nhớ, không chạy
  tiếp từ giữa chừng: chạy lại là một buổi mới.
- Bốn đường dẫn phải tuyệt đối, dạng `/x/...`, chỉ gồm chữ, số và `. _ / + -`.
- Kết quả ở `<results>/pathb9-rtx-<giờ>/`: `session.log` (toàn bộ đầu ra), `step<k>*.txt`, `tree-check.txt`, `fake/`, `real/`; log của
  gpu-run.sh ở `<gpu-logs>/gpu-pathb9-rtx-<giờ>-{lockcheck,fake,watch,p1,p2}.log`.
- Script CHƯA chạy thật lần nào trên Windows: chỉ kiểm cú pháp và test trên home1 (lệnh giả, và bước 0-5 với kit thật trên POSIX).

## 4. Log thô và cách đo tải

Một lượt `measure` có hai phần.

**Metadata** `RTX_META`:

- HEAD, tree, cây sạch (toàn bộ nguồn git theo dõi, mục 3.0; không gồm cấu hình Cargo ngoài cây hay môi trường, mục
  7), băm kit, băm parser Linux đã ghim;
- SHA-256 của workload (mọi nguồn định nghĩa workload, mục 3.0) và của tệp chạy;
- host, OS, Python, tên CPU, số luồng, `rustc -Vv`, `cargo -V`;
- chế độ năng lượng, nguồn điện, adapter mong đợi, nội dung tệp khoá (`lock`) và thẻ của lượt (`lock_tag`),
  `CARGO_TARGET_DIR`, giờ UTC bắt đầu (tới micro giây, lấy lúc bắt đầu `measure`, trước build); `counters` (`windows` hay `fake`).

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
  `PATHM`, hằng đăng ký, số học hữu tỉ, trung vị `stats`, kiểm chuỗi khung `_frames_of`, dải thước đo. Phần KẾT LUẬN của kit
  Linux (`key_status`, `combine`) không được dùng: kit này không dùng chúng (mục 1).
- Trước khi import, nó so SHA-256 của tệp đó (CRLF đổi LF) với `LINUX_PARSE_SHA256`. Khác thì PARSE_ERROR [kit.linux].
  Mọi sửa ở kit Linux buộc xem lại phần dùng chung rồi ghim lại (`test_linux_parser_pin`).
- Băm này nằm trong `RTX_META linux_parse=` của mọi log [meta.linux]. Băm của chính kit này nằm ở `kit=` [meta.kit]:
  log phải đọc bằng parser của đúng kit đã đo.
- `test_run.py` đối chiếu lịch xoay cảnh GPU và tập ký tự mã hoá của `kitlib` với chuỗi nguồn của `frame_report.rs`.

### 5.1 Phát hiện về kit Linux (#171)

Mục 3 của Codex pathb9rtx-r4. Kit Linux `changes/WP-PATH-perf/` thuộc #171 và KHÔNG được sửa ở PR này. **Đã xử lý ở nhánh
base** (`feat/wp-path-b9`, đã gộp vào nhánh này): `KIT_META` nay có `inputs=`, băm đầu vào do `inputs.py` tính, và `KIT_FILES`
có thêm `inputs.py`, `test_inputs.py`. Phần dưới giữ lại phát hiện như lúc báo, theo kit Linux khi đó.

- **Lỗ hổng.** `kit_meta` của `changes/WP-PATH-perf/run.sh` ghi `fr=` = SHA-256 của `frame_report.rs` của gốc cây đo,
  và `kit=` = băm `KIT_FILES` (`parse.py prepare.sh probe_frame.rs probe_tess.rs run.sh test_parse.py
  test_property.py`). Không phần nào băm `crates/macon-engine/examples/frame_report/path_fixtures.rs`, tệp chứa trực
  tiếp hình H1-H3, các cảnh miss và burst của chế độ `path`. Fixture đổi sau khi dựng cây đo thì `KIT_META` có thể không
  đổi.
- **Hệ quả.** Các số liệu Linux đã đo không phụ thuộc lỗ hổng này: cây đo là `git archive` cố định theo commit
  (`a=` của `KIT_META`, từ `.bench/commits`), nên fixtures của lượt đo là fixtures của commit đó. Nhưng `KIT_META` tự nó
  không chứng minh được fixtures: hai cây cùng `a=`, `kit=`, `fr=` mà khác `path_fixtures.rs` (cây bị sửa tay sau khi
  dựng) cho cùng một dòng `KIT_META`.
- **Đề xuất sửa khi đó** (base chọn trường `inputs=` thay cho `fixtures=`): `kit_meta` băm cả thư mục fixtures, ví dụ thêm một
  trường `fixtures=` = SHA-256 của các dòng `<tên> <sha256>` của mọi tệp `git ls-files` trong
  `crates/macon-engine/examples/frame_report/` (hay thêm thư mục đó vào `KIT_FILES`, như kit RTX băm toàn bộ nguồn
  workload ở mục 3.0), parser Linux đòi trường mới và so nó giữa hai lượt, test đổi một byte ở `path_fixtures.rs` ⇒
  `KIT_META` đổi. Sửa `parse.py` của kit Linux thì `LINUX_PARSE_SHA256` của kit RTX phải ghim lại (mục 5).

## 6. Thay đổi ở `frame_report` (chỉ thêm)

Issue #177 cần đo GPU của path ở 1080p và ở ba cấu hình MSAA. `frame_report` trước đó không có chế độ nào làm việc này:

- `path` không chọn được MSAA;
- không chế độ nào đo thời gian GPU của path ở 1080p.

Vá ngoài repo thì mã đo không qua CI (fmt, clippy, build), và PM phải dựng cây riêng. Vì vậy thay đổi được đặt trong
`crates/macon-engine/examples/frame_report.rs` và chỉ THÊM:

- **`--msaa off|x4|auto`** cho `path` và `path-gpu`. Mặc định `off`. Khi có cờ, `path` in thêm một dòng `PATHG config`
  (`adapter` = tên do bộ vẽ offscreen báo qua `adapter_name`, `backend=unverified`, cờ `--software`) sau tiêu đề, và
  trước dòng của mỗi kịch bản burst một dòng `PATHG burst scenario=B<k> adapter=unverified backend=unverified`. Không
  có cờ thì đầu ra của `path` giống từng byte như trước; kit Linux gọi `path` không có cờ (và bỏ qua mọi dòng `PATHG`).
- **Chế độ mới `path-gpu`**: cảnh `blank` và ba cảnh `H1`, `H2`, `H3` của `path`. Mức `GpuTimings`, scale 1,5,
  5 + 200 + ≤ 8 khung mỗi cảnh. In `PATHG config`, một dòng `PATHG gpu` mỗi cảnh mỗi vòng (đủ danh sách mẫu GPU), rồi
  `PATHG done`. `--adapter-only` chỉ in `PATHG config` và `PATHG done`; driver dùng nó để kiểm adapter trước khi đo.
- **`--first-round`** nay nhận cả `path-gpu`. Thông báo lỗi cũ giữ nguyên.
- **Cận số vòng** (chỉ họ `path`: `path`, `path-gpu`; mục nhỏ 6 của Codex pathb9rtx-r8): `--first-round` +
  `--rounds` phải ≤ 1 000 000, không thì lỗi đối số (mã 2). Nhờ cận, các phép cộng số vòng của họ đó
  (`first_round + local`, `(k + round) % n`, `rounds + 1`) không thể tràn. Chế độ cũ (`overhead`, `copy`, `window`,
  `gradient`, `shadow`, `viewports`) không bị áp cận: hành vi CLI của chúng không đổi.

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
- **Adapter**: driver từ chối adapter phần mềm. Nhưng `wgpu` có thể chọn GPU tích hợp trên laptop hai GPU; khi đó tên do
  bộ vẽ báo không chứa `RTX 5060` và lượt bị từ chối (mã 3). Sửa bằng cài đặt "High performance GPU" của Windows cho
  `frame_report.exe` hay `python.exe`, rồi chạy lại.
- **Định danh GPU = tên do bộ vẽ báo; backend không xác minh.** API công khai của bộ vẽ chỉ cho TÊN adapter
  (`OffscreenRenderer::adapter_name`), và việc này không thêm `pub`. Định danh của lượt là tên đó, lấy từ CHÍNH từng
  bộ vẽ tham gia đo: bộ vẽ của `ADAPTER_CHECK`, của phần hit/miss/reject mỗi lần chạy `path`, và của mỗi lần chạy
  `path-gpu`. Parser đòi: tên chứa chuỗi kỳ vọng [adapter.expect], không phải adapter phần mềm [adapter.software], mọi
  bộ vẽ báo cùng một tên [adapter.stable], hai lượt cùng tên [adapter.pair]. `frame_report` không chọn adapter lần thứ
  hai: một lần chọn riêng không chứng minh được bộ vẽ đang đo dùng đúng adapter đó. Vì vậy:
  - backend (DX12/Vulkan), loại thiết bị, driver, vendor và có timestamp không đều KHÔNG được xác minh. Mọi dòng
    định danh ghi `backend=unverified` [adapter.backend]; dòng VERDICT ghi `backend=unverified`. Adapter không có
    timestamp chỉ lộ ra ở số liệu: `samples=0`, vòng không dùng được [gpu.valid];
  - hai adapter cùng tên (cùng card ở hai backend, hay hai card giống nhau) KHÔNG phân biệt được. Log của chúng giống
    hệt nhau; parser không giả vờ kiểm (`test_same_name_on_two_backends_is_not_distinguishable`);
  - phần burst (`headless::run`) tạo bộ vẽ riêng, và `Context`, `Image`, `FrameStats` không mang tên adapter: không có
    đường lấy tên mà không thêm `pub`. Mỗi kịch bản ghi `PATHG burst ... adapter=unverified` [adapter.burst]; phần đó
    không phải bằng chứng định danh và không dùng cho kết luận về GPU (`burst_identity=none` ở dòng VERDICT).

  Nếu chủ dự án muốn xác minh backend (và định danh của phần burst), cần một accessor công khai, ví dụ
  `Renderer::adapter_backend()` hay một `adapter_info()` trả bản sao thông tin adapter của bộ vẽ, cộng một đường cho
  headless. Đó là API công khai mới: đề xuất xin duyệt riêng, không làm trong bộ công cụ này.
- **Quyền sở hữu khoá: giới hạn đã biết, không phải bảo đảm.** Driver không chứng minh được theo nghĩa mật mã rằng
  khoá là của lượt này. Nó tin khoá khi: thẻ khớp biến `MACON_GPU_LOCK_TAG`, tiến trình `pid=` của thẻ còn sống, là tổ
  tiên của driver, có dòng lệnh `gpu-run.sh <worktree> <tên lượt của thẻ>`, và khoá do gpu-run.sh tạo nguyên tử. Ai đó
  tự ghi tay một thẻ khớp biến môi trường rồi chạy driver dưới một script tên `gpu-run.sh` (hay dưới gpu-run.sh thật với
  tệp khoá ghi tay) thì driver VẪN tin. Cách phát hiện lách: `results/gpu-<tên>.log` của gpu-run.sh thật phải có cho
  đúng tên lượt và giờ trong `RTX_META lock_tag=`, dòng `== gpu-run <tên>` ở đầu log đó trùng HEAD của lượt, và không
  có hai log gpu-run chồng thời gian. Khoá mất rồi trở lại đúng thẻ GIỮA hai lần kiểm thì không thấy được (không lần
  kiểm nào rơi vào khoảng đó; `test_gpulock` có ca này và mô hình ghi nó là "đúng"). Nhờ giám sát (mục 3.3), khoảng đó
  khi một tiến trình dùng GPU đang chạy chỉ còn ≤ 1 s, cộng lúc tạo tiến trình.
- **Phạm vi của bằng chứng nguồn gốc binary: giới hạn đã biết** (mục 4 của Codex pathb9rtx-r8; cam kết được THU HẸP,
  cơ chế không mở rộng). `tree_clean=1` cùng `head`, `tree`, `workload` và băm tệp chạy chỉ chứng minh: nguồn mà git
  THEO DÕI khớp HEAD, không có tệp chưa theo dõi nào ngoài thư mục miễn trừ, và tệp chạy đo là tệp build ra trong
  lượt. Chúng KHÔNG chứng minh các đầu vào build ngoài phạm vi đó: tệp bị Git bỏ qua (`.gitignore`, `info/exclude`;
  vd. một `.cargo/config.toml` bị ignore trong repo), `.cargo/config*` ở thư mục cha hay ở `CARGO_HOME`, và biến môi
  trường mà lệnh Cargo của driver thừa hưởng (`CARGO_*`, `RUSTFLAGS`, `RUSTC_WRAPPER`...; driver chỉ ghi
  `CARGO_TARGET_DIR` vào `target_dir`). Những thứ đó vẫn có thể đổi binary mà `tree_clean` vẫn là 1. Việc của WP triển
  khai (chưa làm ở đây): ghi chúng vào metadata (vd. `env_pins=`) như thông tin cho parser, không tính vào "sạch".
- **Kiểm chủ khoá cần `ps` của MSYS**: driver tìm chính nó trong `ps -e -l` theo WINPID và đọc dòng lệnh ở `ps -e -f`
  (MSYS in dòng lệnh đầy đủ, không dấu nháy; thử trên máy dev 2026-12-21: `bash /.../watch.sh 300` hiện đủ đối số).
  Chạy driver từ PowerShell hay cmd (không qua bash của MSYS) thì không có dòng đó và lượt thật bị từ chối (mã 2,
  `no_driver`). Worktree có khoảng trắng làm lệch đối số của dòng lệnh ⇒ `not_gpu_run` (từ chối).
  **`ps -e -f` có thể tự sập**: trên máy dev 2026-12-22 (MSYS 3.6.6), gọi từ Python, nó thoát mã 1536 hay 2816 với stdout
  rỗng khi đọc dòng lệnh của một tiến trình `claude` đang chạy; có sập hay không còn tuỳ biến môi trường (bỏ `PATH` hay
  `PSMODULEPATH` thì chạy được). Driver từ chối đúng (mã 2, `no_table`), không coi là "không có ai". Gặp `no_table` ở bước
  1, 2 dưới: đóng các phiên `claude` (đằng nào cũng cần để máy yên) rồi chạy lại.
- **KỊCH BẢN DƯỚI CHƯA CHẠY. PM chạy nó (cần chủ dự án cho phép dùng máy dev) TRƯỚC khi thu số liệu chính thức, và lưu
  toàn bộ đầu ra ở `<results>/pathb9-rtx-manual/` (bản chép đầu ra của từng bước, `<gpu-logs>/gpu-pathb9-rtx-*.log`,
  `<results>/pathb9-rtx-*/rtx-*.log`). KIT CHƯA ĐƯỢC DÙNG ĐỂ THU SỐ LIỆU CHÍNH THỨC cho tới khi kịch bản qua đủ 7
  bước (0-6)** (mục 4 của Codex pathb9rtx-r4, mục 2 của r5). Test tự động của phần khoá chạy trên home1 (POSIX, gpu-run.sh
  GIẢ; `StubIntegrationTest` bỏ qua trên Windows). Trên máy dev (Git Bash, Python 3.10, 2026-12-21) mới chỉ kiểm tay
  `lock-status` dưới gpu-run.sh GIẢ (`ps_pid` đổi đúng pid Windows ⇒ pid MSYS, chuỗi tổ tiên tới gpu-run.sh, khoá ghi
  tay ⇒ `not_gpu_run`), với `gpulock.py` TRƯỚC khi có giám sát (mục 3.3) và `provenance.py` (mục 3.0). Chưa chạy dưới
  gpu-run.sh thật, chưa chạy `measure`. Nhánh Windows của `proctree.py` (thu hồi cả cây bằng Job Object:
  `CreateJobObjectW` + `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, `CREATE_SUSPENDED` + `AssignProcessToJobObject` +
  `ResumeThread`, `TerminateJobObject`, `ActiveProcesses`) CHƯA chạy trên Windows lần nào: KHÔNG được coi là đã kiểm.
  Test trên home1 chạy nhánh POSIX với tiến trình thật và logic Windows với `JobApi` giả (ranh giới mock hạn chế: lời
  gọi ctypes thật, bố cục struct ngoài phép đo kích thước x64, và việc Windows có thật sự dồn cháu vào job hay không
  đều chưa được kiểm); bước 6 dưới là lần chạy đầu. Chèn lỗi vét cạn (mục 1-3 của Codex pathb9rtx-r7) cũng chỉ chạy
  logic Windows trên bản giả. Mục 5 của r7 đề nghị hoàn thành bước 6: đó là ĐIỀU KIỆN TRƯỚC khi dùng kit thu số liệu
  chính thức. Chủ dự án đã cho phép PM chạy bước 6 và buổi kiểm `--fake` (PR #203, 2026-12-22), với điều kiện sửa phép
  hỏi tiến trình như mục 3.3; bước 6 CHƯA chạy, không được coi là đã kiểm. Riêng truy vấn của `sysquery.py` (PowerShell,
  `tasklist`; chỉ đọc danh sách tiến trình) đã chạy thử trên máy dev 2026-12-22, cả ca `Get-CimInstance` lỗi.
  Parser từ chối báo số của log thật khi thiếu bằng chứng bước 6 (cổng chấp nhận, cuối mục 3.0).

  `session.sh` (mục 3.5) tự chạy cả 7 bước dưới trước khi đo và dừng khi một bước không đạt; phần dưới là bản chạy tay, và là
  nơi ghi tiêu chí.

  Kịch bản cho PM (bước PM, cần chủ dự án cho phép dùng máy dev; không cần GPU: mọi bước dùng `--fake`). Chạy trong Git
  Bash, từ `<worktree>` ở đúng commit sẽ đo, tuần tự. Chỗ giữ chỗ như mục 3, thêm: `<pm>` là thư mục chứa `gpu.lock`
  (`MACON_GPU_LOCK` của gpu-run.sh), `<gpu-logs>` là thư mục gpu-run.sh ghi `gpu-<tên>.log`. Mỗi bước chạy vào thư mục
  `--out` mới.

  ```sh
  cd <worktree>
  # 0. Cây sạch TOÀN BỘ (mục 3.0). Phải không in gì. Có dòng nào (vd. `?? .fix4/`) thì dọn rồi mới chạy tiếp.
  git status --porcelain --untracked-files=all

  # 1. Ngoài gpu-run.sh: phải từ chối. Đúng: in `LOCK_STATUS os_pid=... ps_pid=<số> ...`, các dòng `LOCK_STATUS chain`,
  #    rồi `LOCK_STATUS code=absent` (không ai giữ khoá) hay `code=other` (lượt khác đang giữ), và `mã=2`.
  MACON_GPU_LOCK=<pm>/gpu.lock MACON_GPU_LOCK_TAG="gpu-x 00:00:00 pid=1" python changes/WP-PATH-perf-rtx/run.py lock-status; echo "mã=$?"

  # 2. Trong gpu-run.sh thật. Đúng: log có `LOCK_STATUS code=ok`, `ps_pid` khác `None`, một dòng `LOCK_STATUS chain`
  #    chứa `gpu-run.sh * pathb9-rtx-lockcheck` (đường dẫn và đối số khác được che bằng `*`), và `GPU_EXIT=0`.
  bash <pm-tools>/gpu-run.sh <worktree> pathb9-rtx-lockcheck "python changes/WP-PATH-perf-rtx/run.py lock-status" 300
  cat <gpu-logs>/gpu-pathb9-rtx-lockcheck.log

  # 3. (`--fake-sleep 1`: vòng quá ngắn thì sai số bộ đếm CPU có thể vượt ±2 % [snap.cpus] khi máy bận; thêm ~31 s.)
  #    Lượt giả trọn đường khoá trong gpu-run.sh thật, kiểm cây sạch như lượt thật (`--repo .`). Đúng: `GPU_EXIT=0`;
  #    dòng đầu của rtx-P1.log có `tree_clean=1`, `head=` bằng `git rev-parse HEAD`, `tree=` bằng
  #    `git rev-parse HEAD^{tree}`, `workload=` và `rustc=`/`cargo=` khác `-`, `lock_tag=` mã hoá của thẻ
  #    `gpu-pathb9-rtx-lockfake HH:MM:SS pid=<số>`; đúng 7 dòng `LOCK_CHECK` (start, round0..round4, end), không dòng
  #    `LOCK_CHECK phase=during_`; dòng cuối `RTX_END status=ok`; parser in các dòng `FAKE ...` và `mã=7` (hay 8; dữ
  #    liệu giả không bao giờ cho 0).
  bash <pm-tools>/gpu-run.sh <worktree> pathb9-rtx-lockfake "python changes/WP-PATH-perf-rtx/run.py measure --fake --fake-sleep 1 --repo . --run P1 --out <results>/pathb9-rtx-lockfake" 900
  cat <gpu-logs>/gpu-pathb9-rtx-lockfake.log
  head -c 3000 <results>/pathb9-rtx-lockfake/rtx-P1.log; echo
  grep -c "^LOCK_CHECK " <results>/pathb9-rtx-lockfake/rtx-P1.log; tail -n 1 <results>/pathb9-rtx-lockfake/rtx-P1.log
  git rev-parse HEAD HEAD^{tree}
  python changes/WP-PATH-perf-rtx/parse.py --allow-fake --run <results>/pathb9-rtx-lockfake/rtx-P1.log; echo "mã=$?"

  # 4. Cây bẩn bị từ chối (không khoá, không GPU). Đúng: hai lần `mã=8`, mỗi thông báo có
  #    `?? crates/macon-engine/src/zz_rtx_probe.rs`, hai thư mục <results>/pathb9-rtx-dirty* không có tệp nào (thước đo
  #    thật kiểm cây TRƯỚC khi đo). Rồi cờ che thay đổi: `mã=8` và thông báo có `SW Cargo.lock`. Bước cuối bỏ cờ, xoá tệp
  #    thử; `git status` phải sạch lại.
  touch crates/macon-engine/src/zz_rtx_probe.rs
  python changes/WP-PATH-perf-rtx/run.py measure --fake --repo . --run P1 --out <results>/pathb9-rtx-dirty; echo "mã=$?"
  python changes/WP-PATH-perf-rtx/run.py gauge --out <results>/pathb9-rtx-dirty-gauge; echo "mã=$?"
  ls -A <results>/pathb9-rtx-dirty <results>/pathb9-rtx-dirty-gauge
  rm crates/macon-engine/src/zz_rtx_probe.rs
  git update-index --skip-worktree Cargo.lock
  python changes/WP-PATH-perf-rtx/run.py measure --fake --repo . --run P1 --out <results>/pathb9-rtx-flag; echo "mã=$?"
  git update-index --no-skip-worktree Cargo.lock; git ls-files -v Cargo.lock; git status --porcelain --untracked-files=all

  # 5. Giám sát khoá trên Windows (mục 3.3): xoá khoá khi một tiến trình giả đang chạy. Cửa sổ Git Bash A chạy lượt giả
  #    có mỗi lần chạy ngủ 30 s:
  bash <pm-tools>/gpu-run.sh <worktree> pathb9-rtx-watch "python changes/WP-PATH-perf-rtx/run.py measure --fake --fake-sleep 30 --run P1 --out <results>/pathb9-rtx-watch" 900
  #    Cửa sổ B, khi A đã chạy ~10 s: kiểm khoá là của lượt này rồi xoá nó (chỉ khi `cat` in `gpu-pathb9-rtx-watch ...`;
  #    in thẻ khác thì KHÔNG xoá, đợi A xong và làm lại):
  cat <pm>/gpu.lock
  rm <pm>/gpu.lock; date +%T
  #    Đúng: A kết thúc trong vài giây sau `rm`; <gpu-logs>/gpu-pathb9-rtx-watch.log có `GPU_EXIT=10`, dòng
  #    `RTX_STOP code=10 ...` và dòng `lỗi: ...` chứa `điểm kiểm during_adapter` (hay `during_r0_0`) và `[lock:absent]`
  #    (hay `[lock:other]` nếu một lượt gpu-run.sh khác vừa lấy khoá). Không còn tiến trình giả: lệnh `sysquery.py`
  #    dưới in `LEFTOVER_ALL none mark=fake_frame_report.py left=0 unclear=0 total=<số, khác 0> ...` và `mã=0`. `mã=1`:
  #    còn sót (các dòng `LEFTOVER`); `mã=2` hay không có dòng `LEFTOVER_ALL`: truy vấn lỗi, hay có tiến trình có thể là
  #    Python mà không đọc được dòng lệnh (các dòng `LEFTOVER_UNREADABLE pid= name=`; `unclear=` khác 0): KHÔNG phải là
  #    không còn tiến trình. `unreadable=` đếm mọi tiến trình không đọc được dòng lệnh (của hệ thống): chỉ để tham khảo.
  cat <gpu-logs>/gpu-pathb9-rtx-watch.log
  python changes/WP-PATH-perf-rtx/sysquery.py fake; echo "mã=$?"

  # 6. Thu hồi cả cây bằng Job Object THẬT (mục 3.3, `proctree.py`; không khoá, không GPU, ~1-2 phút): mọi kiểm
  #    `TREE_CHECKS` của `test_proctree.py` với tiến trình thật. Cây ba cấp: gốc → trung gian ĐÃ THOÁT → cháu ngủ
  #    120 s; sau `stop_and_verify` cháu PHẢI chết (kiểm độc lập bằng `Get-CimInstance`, theo pid do cháu ghi và dấu
  #    `rtx-tree-<số>` riêng của lần kiểm trong dòng lệnh), gốc còn chạy hay đã thoát. Thêm: dừng cây giả thất bại ⇒
  #    phải báo `còn 2 tiến trình`; chỉ dừng gốc ⇒ phải báo `còn 1 tiến trình`; lần chạy thoát bình thường để lại cháu
  #    ⇒ cháu bị dừng; lần chạy và build quá hạn; cháu xin `CREATE_BREAKAWAY_FROM_JOB` bị từ chối hay vẫn bị dừng; logic
  #    với `JobApi` giả, chèn lỗi vét cạn trên thế giới giả. Đúng: dòng `TREE_META kit=... head=<HEAD> tree=<tree> ...`, 22 dòng `TREE_CHECK <tên> ok`,
  #    dòng `TREE_CHECK_ALL ok platform=win32 ...` và `mã=0`; rồi `LEFTOVER_ALL none mark=rtx-tree- left=0 unclear=0
  #    total=<số, khác 0> ...` và `mã=0` (không còn tiến trình nào của bước này; cách đọc mã như bước 5). Một dòng `ngoại lệ QueryError ...`
  #    nghĩa là truy vấn tiến trình lỗi: bước 6 không đạt, không phải cháu đã chết. Một dòng `ngoại lệ TreeError ...`
  #    (gán vào job hay chạy tiếp lỗi) nghĩa là driver sẽ từ chối chạy (mã 6) trên máy này: gửi lại nguyên văn.
  #    Hai lệnh ghi vào MỘT tệp, mỗi lần chạy bước 6 một tệp mới: đó là `--tree-check` của parser (cổng chấp nhận, cuối mục
  #    3.0). Chạy trong Git Bash: `>` của PowerShell 5 ghi UTF-16, parser từ chối.
  mkdir -p <results>/pathb9-rtx-manual; T=<results>/pathb9-rtx-manual/tree-check.txt; ls "$T"   # phải chưa có tệp
  python -c "import sys; sys.path.insert(0, 'changes/WP-PATH-perf-rtx'); import test_proctree as t; sys.exit(t.manual_tree_check())" > "$T"; echo "mã=$?"
  python changes/WP-PATH-perf-rtx/sysquery.py tree >> "$T"; echo "mã=$?"
  cat "$T"
  ```

  Cách đọc: bước 0, 1 chỉ đọc. Bước 2 là đường khoá thật (đổi pid Windows ⇒ MSYS, chuỗi tổ tiên tới gpu-run.sh thật).
  Bước 3 là trọn lượt `measure` trong khoá thật, với kiểm cây sạch, ghim HEAD/tree/toolchain/workload trên Windows
  (`git`, `rustc -Vv`, `cargo -V` chạy từ Python). Bước 4 là từ chối cây bẩn (mã 8). Bước 5 là giám sát: trên Windows
  driver dừng cả cây bằng Job Object (`TerminateJobObject`). Bước 6 là thu hồi cả cây với Job Object thật (lần đầu
  nhánh Windows của `proctree.py` chạy; trước đó nó KHÔNG được coi là đã kiểm). Xoá khoá ở bước 5 an toàn cho lượt khác: lượt giả không dùng GPU, một
  gpu-run.sh đang chờ có thể lấy khoá ngay (driver khi đó thấy `other` và dừng), và gpu-run.sh của bước 5 không xoá khoá
  của lượt khác. Bất kỳ bước nào sai thì KHÔNG chạy mục 3.3: gửi lại toàn bộ đầu ra của kịch bản và các tệp
  `<gpu-logs>/gpu-pathb9-rtx-*.log`, `<results>/pathb9-rtx-*/rtx-P1.log`. Chỉ khi cả 7 bước (0-6) đúng thì PM mới dùng
  kit để thu số liệu chính thức (mục 3.2-3.4).
- **Cây sạch theo git: điều không kiểm.** `git status` không liệt kê tệp bị bỏ qua (`.gitignore` của repo: `/target`,
  `*.bak*`, `__pycache__/`, `*.pyc`; `info/exclude` của máy, vd. `.strix/`). Một tệp như vậy chỉ vào được build nếu mã
  đã commit nạp nó (`#[path]`, `include_bytes!`, build script), hay nếu nó là cấu hình của cargo/rustup (vd. ai đó thêm
  `.cargo/` vào `info/exclude`). Trường hợp đầu do HEAD quyết định; trường hợp sau là lách có chủ đích, không phát hiện
  được. Tệp chưa theo dõi trong thư mục miễn trừ (`--out`, `target-gpu`) chỉ vào build qua mã đã commit trỏ tới nó.
- **Huỷ hay lỗi giữa lượt** (Ctrl+C, lỗi đọc ống, lỗi tạo tiến trình bận của thước đo): driver dừng và thu hồi mọi
  tiến trình con đã tạo cùng hậu duệ trong phạm vi hệ điều hành giữ (mục 3.3: Windows dừng cả Job Object, POSIX dừng cả nhóm tiến trình; xác
  minh cây trống, không theo pid) rồi mới thoát. Log khi đó thiếu `RUN_END` hay `RTX_END`, nên parser từ chối nó. Mọi
  lần chờ thu hồi có hạn (`REAP_TIMEOUT` = 30 s); cây còn tiến trình ⇒ mã 6, thông báo nêu cây, số tiến trình còn sót
  và lỗi của công cụ dừng (không nuốt lỗi). Giới hạn còn lại (hậu duệ tự ra nhóm trên POSIX, lệnh phụ ngắn): mục 3.3.
- **Chưa kiểm trên Windows thật**: nhánh ctypes (gồm Job Object, `CREATE_SUSPENDED` + `AssignProcessToJobObject` +
  `ResumeThread` của `proctree.py`), `tasklist`, `powercfg`, `nvidia-smi`, `GetSystemPowerStatus` chỉ được
  viết theo tài liệu API. Test trên home1 (Linux) chạy nhánh giả. Bước 3.1 là lần đầu các nhánh này chạy.

### 7.1 Còn lại (Codex pathb9rtx-r7, chưa sửa)

Vòng sửa cuối của PR #203 chỉ đóng hai mục CHẶN về bằng chứng bước 6 (HEAD/tree, giờ của `LEFTOVER_ALL`), mục in dòng lệnh và hai
mục nhỏ về tài liệu. Các mục sau CÒN NGUYÊN:

- **CHẶN, chờ chạy thật**: nhánh Windows của `proctree.py` chưa chạy trên Windows lần nào; chỉ bước 6 đóng được mục này. Parser
  không báo số nào của log thật trước đó.
- `proctree.py` (`_thread`, `_halt`): `t.start()` chạy trước khi luồng được ghi vào `_threads` và trước khi `_handed` được cập
  nhật. Ngắt đúng giữa các dòng đó thì thông tin sở hữu luồng/ống có thể lệch, và `stream.close()` của đường hoàn tác không có hạn.
- `parse.py` (`check_snaps`, `load_gauge`): không đối chiếu tổng `wall_ns` của các lần chạy với khoảng giữa hai ảnh chụp của vòng.
- `--expect-adapter` rỗng (hay chỉ khoảng trắng) được nhận và làm mất phép kiểm tên adapter. Đừng truyền cờ này: mặc định là
  `RTX 5060`, và `session.sh` không truyền. `RTX_META expect_adapter=` ghi giá trị đã dùng.
- `run.py` (`cmd_measure`, `cmd_gauge`): vài đường lỗi (vd. `tasklist` lỗi sau khi mở log) thoát mà không gọi `finish()`; tệp do
  tiến trình thoát đóng, log thiếu `RTX_END` nên parser từ chối.
- `test_gpulock.py` (`watch_problem`): đo bằng `time.time()` với ngưỡng cứng 3 s; máy chạy test bị lập lịch chậm hay chỉnh giờ thì
  test có thể đỏ oan.

Bác bỏ: "`enc("-")` và `enc("")` cùng cho `-`". `-` không thuộc bảng ký tự an toàn, nên `enc("-")` là `%2D`; hai chuỗi đi về
đúng (`EncodingTest.test_round_trip_and_rust_alphabet` có cả hai ca).

## 8. Kiểm của bộ công cụ (home1, không GPU)

```sh
python3 -m unittest discover -s changes/WP-PATH-perf-rtx -p "test_*.py"
```

- `test_parse.py`: mỗi mã ô của `CROSS_RULES` có ít nhất một đột biến và cho đúng loại kết quả (E ⇒ mã 2, D ⇒ mã 1,
  V ⇒ mã 2, I ⇒ khoá mất vòng, `THIẾU_VÒNG`). Quét mọi trường của mọi loại dòng: xoá, lặp, giá trị sai miền ⇒ mã 2.
  Số GPU rất lớn hay rất nhỏ so với 0,5 ms vẫn chỉ là số liệu (không ĐẠT, không KHÔNG ĐẠT); mọi vòng bẩn ⇒
  `used=0/5`. Stdout CRLF và lẫn LF/CRLF; khoá (thẻ, `LOCK_CHECK`, hai driver cùng lúc); thời lượng thước đo.
- `test_parse.py` (cổng chấp nhận, `TreeGateTest`): log thật ở cả ba chế độ mà thiếu bằng chứng bước 6 ⇒ [tree.gate], không in số;
  30 dạng bằng chứng hỏng (nền tảng, kit, HEAD, tree, máy khác, thiếu/lặp/lỗi một kiểm, tệp cụt, còn sót, không rõ, xong sau khi lượt
  bắt đầu...) bị từ chối; đầu ra của chính `manual_tree_check` và `sysquery.py` được nhận; log giả không cần.
- `test_property.py`: bộ sinh log và mô hình tham chiếu viết độc lập với parser (trung vị, hạng gần nhất, làm tròn của
  riêng nó). Parser phải cho đúng từng dòng `RTX_DATA` của khoá GPU. Các số quanh 0,5 ms và quanh tải 1,0 lõi. Đột
  biến cấu trúc thì mô hình tính lại; đột biến văn bản trên dòng cấu trúc thì phải bị từ chối. Seed: `RTX_PROP_SEED`;
  số ca: `RTX_PROP_SCALE`.
- `test_parse.py` (định danh, `IdentityTest`): hai bộ vẽ báo tên khác nhau ⇒ [adapter.stable]; tên không chứa chuỗi
  kỳ vọng ⇒ [adapter.expect]; phần burst ghi tên hay backend, thiếu dòng `PATHG burst` ⇒ [adapter.burst],
  [adapter.backend]; hai adapter cùng tên khác backend: không phân biệt được, báo cáo ghi `backend=unverified`.
- `test_run.py`: lịch, mã hoá, từ chối adapter phần mềm/tên khác/backend được tuyên bố (exit 3, tên adapter trong log),
  khoá (tệp, nội dung, biến ⇒ mã 2; khoá đổi giữa lượt ⇒ mã 5), tiến trình con không thu hồi được ⇒ mã 6 trong thời
  gian có hạn, cả trên đường thoát vì lỗi (Ctrl+C, lỗi tạo tiến trình bận); cây thật: `test_proctree.py` (dưới). Cờ thời
  gian: `nan`, `inf`, `0`, số âm ⇒ mã 2. HEAD/nguồn đổi trong lúc build (mã 2) hay
  giữa lượt (mã 7), cận số vòng chỉ ở họ `path`, chế độ cũ không bị áp (chạy `frame_report` thật ở
  `RTX_FRAME_REPORT`, bỏ qua nếu không đặt), luật nguồn
  (không `taskset`, `/proc/`, không ghi/xoá khoá, run.py không tự đọc khoá hay bảng tiến trình, không ghi đè log), chạy
  trọn `--fake`, `--fake-sleep` tới được `fake_frame_report.py` (kịch bản kiểm tay mục 7, bước 5).
- `test_proctree.py` (mục 1, 2 của Codex pathb9rtx-r6): logic Job Object với `JobApi` giả, chạy mọi nơi (job có
  KILL_ON_JOB_CLOSE trước khi tạo tiến trình, tạo treo, gán rồi mới chạy tiếp; `ActiveProcesses` còn > 0 ⇒ báo số sót,
  kể cả khi `TerminateJobObject` báo xong; gán/chạy tiếp lỗi ⇒ `TreeError`, không chạy ngoài job; đóng job sau cùng;
  bố cục struct x64). Cây ba cấp THẬT trên POSIX (gốc → trung gian ĐÃ THOÁT → cháu còn sống), mỗi hậu duệ kiểm ĐỘC LẬP
  bằng `ps` của test theo pid do chính nó ghi và dấu riêng của lần kiểm: cơ chế thật ⇒ không sót, cháu chết (gốc còn
  chạy hay đã thoát); dừng cây giả thất bại ⇒ báo 2 tiến trình sót; chỉ dừng gốc ⇒ báo 1; đường thường để lại cháu ⇒
  cháu bị dừng; lần chạy quá hạn ⇒ exit -1 hay mã 6; build quá hạn ⇒ mã 11 (cây đã dừng) hay mã 6; killpg không gửi khi
  gốc đã được thu hồi; `communicate` không thu hồi gốc. Giới hạn ghi bằng test: cháu tự `setsid` ngoài khả năng của
  killpg. Chèn lỗi VÉT CẠN (mục 1-3 của Codex pathb9rtx-r7; bảng trạng thái mục 3.3): mỗi lời gọi có thể lỗi của vòng
  đời (`start` → `stop_and_verify`) là một điểm (tên, lần thứ k), tự sinh từ vết của bản giả (Job Object và nhóm tiến
  trình trên thế giới giả, đồng hồ giả); chèn lỗi từng điểm, mọi cặp (p, q) với q sau p trong vết của lần chỉ lỗi p, và
  từng lời gọi ở luồng nền theo tên. Bất biến kiểm trên thế giới giả, độc lập với `proctree`: không chạy ngoài job,
  không killpg sau khi gốc đã thu hồi; `start` lỗi mà còn tiến trình sống ⇒ `TreeError` "hoàn tác KHÔNG xong"; không
  nuốt lỗi (mọi lỗi đã chèn có trong thông báo khi đã báo); handle mở = đóng, hay lỗi đóng đã báo VÀ handle vẫn được
  giữ; mọi ống đã đóng. POSIX thêm tiến trình thật: mỗi `Thread.start` lỗi khi cây ba cấp đã chạy ⇒ "hoàn tác xong",
  không còn tiến trình (kiểm bằng `ps` của test); `waitid` lỗi ⇒ vẫn dừng và xác minh được. Mọi tên điểm ở cột 2 của
  bảng trạng thái phải đã được chèn lỗi. Ở phần Job Object, thế giới giả nằm DƯỚI lớp ctypes: `JobApi` thật chạy trên
  `kernel32` giả (`WorldKernel32`: hàm lỗi chỉ trả giá trị lỗi như Win32), nên bỏ kiểm giá trị trả về là đỏ (mục 1 của
  Codex pathb9rtx-r9). 44 đột biến (`TREE_MUTANTS`: bỏ KILL_ON_JOB_CLOSE, bỏ CREATE_SUSPENDED, gán lỗi
  vẫn chạy tiếp, bỏ kiểm `ActiveProcesses`, kiểm chỉ cha, killpg thành kill(pid), bỏ `start_new_session`, chờ gốc bằng
  `wait()`, killpg khi gốc đã thu hồi, bỏ kết quả xác minh, đường thường không dừng cây, build không hạn; và của r7: bỏ
  khối bảo vệ quanh `t.start()`, hoàn tác nuốt lỗi vẫn báo đã dừng, đặt `job = None` trước khi đóng, bỏ gom lỗi dọn,
  lỗi đóng handle chỉ báo khi còn sót, không chờ được gốc bị nuốt, hoàn tác không dừng gốc qua handle; của r8: nuốt lỗi
  đọc ống, nuốt lỗi chờ gốc, `communicate` không ném lỗi luồng phụ, phép đếm hay `ps` không nhận hạn còn lại, gọi lại
  không đóng lại handle; của r9: bỏ kiểm giá trị trả về của `CloseHandle`, đóng handle luồng hay snapshot không kiểm,
  tạo cây ngoài phạm vi quản lý ở từng chỗ tạo (4), cây chỉ được ghi sau khi `start` trả về hay không tự ghi mình,
  `child_scope` không thu hồi; của r10: coi mọi giá trị 0 của `Thread32First`/`Thread32Next` là hết danh sách, coi hết
  danh sách là lỗi, thước đo thu hồi ngoài phạm vi, không có lưới cuối ở `main`, Ctrl+C bỏ dở việc thu hồi, hoàn tác bị
  cắt ngang không dừng gốc qua handle, ngắt giữa `Popen` và `attach` không biết nhóm; và của r6b: một cây lỗi làm bỏ các
  cây sau, không chờ luồng phụ kết thúc) phải bị bắt. Ctrl+C ngay sau `proctree.start` và ngay sau `run.spawn` (chèn ở cả năm chỗ
  tạo tiến trình con, tiến trình thật) ⇒ cây đã dừng, KeyboardInterrupt được ném tiếp. Mục 1 của r10: Ctrl+C sau từng
  bước của vòng thước đo (tiến trình thật), và ở MỌI dòng của `run.py`/`proctree.py` mà lượt `gauge` chạy qua
  (`sys.settrace` trên tiến trình giả; hai cơ chế, và khi đang hoàn tác một lần gán job lỗi; in `INTERRUPT_POINTS`) ⇒
  không còn tiến trình sống. Chưa chèn Ctrl+C theo dòng vào lượt `measure`: nó dùng cùng khung, giữ bằng quy tắc nguồn.
- `test_sysquery.py` (mục 3.3, truy vấn trạng thái bằng lệnh ngoài; dòng lệnh in ra đã che): 14 ca hỏi × 8 dạng lỗi (không chạy được, quá hạn, mã
  khác 0 có và không có stdout, stderr, stdout rỗng, chỉ khoảng trắng, đầu ra cụt) tiêm ở `subprocess.run`, mỗi ca phải cho
  đúng kết quả "không chắc" của nó, và phải trả lời đúng khi không lỗi; 16 bảng mã 0 thiếu dấu hiệu dương hay sai dạng; các
  dạng lỗi của `ask` với tiến trình con thật; một tiến trình thật còn sống rồi đã chết. 20 đột biến phải bị bắt. Trên Windows
  thêm ca `Get-CimInstance` lỗi thật; trên home1 kịch bản PowerShell chỉ được kiểm bằng chữ và đầu ra giả.
- `test_session.py`: `session.sh` thật với lệnh giả ghi lại lời gọi: đúng thứ tự và đối số; mỗi lời gọi lỗi, hay thoát 0 ở chỗ phải
  bị từ chối ⇒ dừng; đầu ra sai ở từng tiêu chí của bước 1-5 ⇒ `KHÔNG ĐẠT` ở đúng bước đó; khoá của lượt khác (có từ trước, lấy
  trước lượt nền, thay ngay trước khi xoá) còn nguyên; SIGINT/SIGTERM/SIGHUP ở bước 2-5, P1, lúc nghỉ và P2 ⇒ dừng ngay, tệp thử,
  cờ, khoá, lượt nền và `target-gpu` không còn; P2 đo đúng tệp chạy của P1 dù mỗi lần build giả ra một tệp khác (bỏ việc giữ
  `target-gpu` thì phải bị bắt); gpu-run.sh dọn dẹp lỗi mà `GPU_EXIT=0` ⇒ chạy tiếp; thiếu chỗ trống ⇒ mã 2; hai đột biến (xoá khoá không xét chủ, không hoàn tác) phải bị bắt; đối số sai hay cây bẩn ⇒ mã 2 và chưa chạy gì. Bước 0-5
  còn chạy với `run.py`, `parse.py`, `sysquery.py`, `git`, `ps` thật trong một repo tạm (gpu-run.sh, `rustc`, `cargo` giả).
- `test_provenance.py` (mục 1 của Codex pathb9rtx-r4): repo git nhỏ dựng trong thư mục tạm, cấu hình git toàn cục tắt.
  Ca bắt buộc qua `run.main` thật (`--fake --repo`, kiểm cây như lượt thật): sửa `rust-toolchain.toml`, sửa
  `Cargo.lock`, `.cargo/config.toml` mới, `.rs` mới chưa theo dõi, `.rs` đã sửa, tệp bị xoá, thay đổi đã stage ⇒ mã 8,
  chưa ghi log; tệp trong `--out`, `target/`, `target-gpu/`, `__pycache__/` ⇒ qua. Bẩn sau build (mã 8), giữa lượt (mã
  8, `failed`; tệp được stage vào thư mục đầu ra cũng là bẩn), commit hay toolchain đổi giữa lượt (mã 7), tệp chạy đổi
  giữa lượt hay trước kiểm adapter (mã 9), luật thư mục miễn trừ (mã 2), metadata ghi đúng
  HEAD/tree/toolchain/workload/`bin`.
  Workload: danh sách đúng (tệp `frame_report*`, mọi tệp trong `frame_report/`, tệp nạp qua `#[path]`/`include_bytes!`,
  không tệp khác hay tệp chỉ nêu trong comment); đổi một byte ở `path_fixtures.rs`, tệp được nạp hay phông ⇒ băm đổi,
  ở tệp khác ⇒ không; `path_fixtures.rs` đổi một byte chưa commit ⇒ mã 8, commit giữa lượt ⇒ mã 7. Tài nguyên nhị
  phân chỉ khác CRLF/LF ⇒ băm khác, nguồn văn bản CRLF/LF ⇒ băm giống. Cờ `assume-unchanged`/`skip-worktree` (đã sửa
  mà `git status` rỗng, hay chưa sửa) ⇒ mã 8. Thước đo thật với cây bẩn ⇒ mã 8 trước khi đo.
  120 kịch bản ngẫu nhiên (`RTX_PROV_SEED`, `RTX_PROV_SCALE`): sửa/thêm/xoá/stage/đổi tên, so `provenance.dirty` với
  mô hình tham chiếu ba bản HEAD/index/cây làm việc. 16 đột biến phải bị bắt: bỏ kiểm cuối lượt, bỏ kiểm trước chạy
  GPU, chỉ kiểm tệp đã theo dõi, bỏ băm binary, bỏ kiểm trước build, bỏ kiểm sau build, miễn trừ cả mục đã theo dõi
  trong thư mục miễn trừ, nhận thư mục miễn trừ lồng nhau, workload bỏ thư mục `frame_report*/`, workload bỏ tệp nạp
  qua `#[path]`/`include_*!`, băm workload không vào ghim, bỏ kiểm cờ `assume-unchanged`/`skip-worktree`, đổi CRLF cả
  tài nguyên nhị phân, không đổi CRLF tệp văn bản, bỏ kiểm sạch ở thước đo, bỏ kiểm stderr của lệnh git.
- `test_gpulock.py`: đọc `ps` (POSIX, MSYS `-f`/`-l`) và đổi pid Windows → MSYS; dòng lệnh của gpu-run.sh. BẢNG TRẠNG
  THÁI: lượt đúng + 7 trạng thái sai (`lose`, `steal`, `kill_owner`, `foreign_owner`, `wrong_cmd`, `ps_fails`,
  `driver_gone`) × 10 loại điểm kiểm (đầu lượt, trước/TRONG (giám sát)/sau kiểm adapter, trước vòng đầu,
  trước/TRONG (giám sát)/sau một lần chạy, giữa lượt, cuối lượt) + hai ca khoá mất rồi trở lại: giữa kiểm trước và lần
  giám sát đầu (không thấy được, giới hạn đã nêu) và trong lúc chạy (giám sát bắt, mã 10): `run.main` thật (trong tiến
  trình, `--fake`) trên tệp khoá và bảng tiến trình giả, so với mô hình tham chiếu viết độc lập (chuỗi kiểm/tạo tiến
  trình/giám sát, mã thoát 2/5/10, mã lý do, điểm kiểm dừng, dòng `LOCK_CHECK`/`RTX_END`). 150 kịch bản ngẫu nhiên
  (`RTX_LOCK_SEED`, `RTX_LOCK_SCALE`). 16 đột biến của `gpulock.py`/`run.py` (bỏ kiểm trước/sau tạo tiến trình, đổi thứ
  tự, không giám sát, giám sát không so nội dung, khoá mất trong lúc chạy trả mã 5, bỏ kiểm chủ sống, chỉ kiểm chủ ở
  lần đầu, bỏ kiểm tổ tiên, dòng lệnh, nội dung, kiểm adapter hay lần chạy không qua `with_gpu_lock`, bỏ điểm kiểm
  giữa lượt hay đầu lượt, mã 2 sau khi mở log) phải bị bắt. Giám sát với tiến trình THẬT (`WatchTest`): tiến trình giả
  của vòng 1 lần 2 xoá tệp khoá hay ghi thẻ khác rồi ngủ 120 s ⇒ driver dừng và thu hồi nó trong ≤ 3 s, mã 10,
  `LOCK_CHECK phase=during_r1_2`, không `RUN_END` của lần đó; 4 đột biến chỉ thấy với tiến trình thật (không giám sát,
  chờ không gọi `watch`, chờ cả hạn một lần không chia lát, khoá mất mà không thu hồi tiến trình) phải đỏ. Tích hợp (POSIX, có bash): gpu-run.sh giả (lấy/trả khoá như bản
  thật) với `ps` thật: lượt giả qua, `lock-status`, gpu-run.sh khác còn sống không phải tổ tiên, tổ tiên không phải
  gpu-run.sh, chủ khoá đã chết, lượt thứ hai không lấy được khoá. Đột biến không bắt được: bỏ lần đọc lại tệp khoá
  sau khi đọc bảng (thế giới giả không đổi khoá GIỮA hai lần đọc của một lần kiểm). Trên Windows chưa chạy (mục 7).
