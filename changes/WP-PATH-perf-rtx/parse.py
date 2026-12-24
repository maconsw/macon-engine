"""Parser và số liệu của đường đo GPU thật WP-PATH b9 trên Windows (issue #177; tài liệu `changes/WP-PATH-perf-rtx.md`).

Đọc log THÔ của `run.py` (driver), kiểm bằng BẢNG KHOÁ (`CROSS_RULES`, mã ô trong ngoặc vuông ở cuối mỗi thông báo) và
BÁO SỐ LIỆU. Bộ công cụ không tự đặt tiêu chí nghiệm thu (quyết định của PM ở mục 4 của Codex pathb9rtx-r1): nó chỉ kết
luận hàng `gpu_chart_10k` (khoá `Off:H3`), theo tiêu chí đăng ký ở `changes/WP-PATH.md` mục 7.1 (2026-12-22): < 3 vòng
dùng được hay có ô D ⇒ `CHƯA_ĐỦ_DỮ_LIỆU`; trung vị p50 qua vòng ≤ 0,5 ms ⇒ `ĐẠT`; trung vị VÀ nhỏ nhất > 0,5 ms ⇒
`KHÔNG_ĐẠT`; còn lại `CHƯA_ĐỦ_DỮ_LIỆU`; hai lượt khác nhau ⇒ `CHƯA_ĐỦ_DỮ_LIỆU`. Mọi số khác mang nhãn `CHƯA_ĐĂNG_KÝ`;
dòng `VERDICT=` ghi rõ phần nào có kết luận (`concluded=`) và phần nào chỉ là dữ liệu (`data_only=`).

Dùng (từ gốc repo):
  python changes/WP-PATH-perf-rtx/parse.py --gauge <rtx-gauge.log>                 thước đo tải nền: GAUGE=PASS|FAIL
  python changes/WP-PATH-perf-rtx/parse.py --run <rtx-P1.log>                      số liệu một lượt
  python changes/WP-PATH-perf-rtx/parse.py --verdict <rtx-P1.log> <rtx-P2.log> --gauge <rtx-gauge.log>
                                                                                   số liệu và kết luận hai lượt (VERDICT=)
  python changes/WP-PATH-perf-rtx/parse.py --lint <stdout> --kind path|path-gpu --msaa Off|X4|Auto --round R
                                                                                   kiểm dạng đầu ra của MỘT lần chạy
                                                                                   frame_report (không kết luận)
  Log thật (`fake=0`) ở ba dạng đầu cần thêm `--tree-check <tệp>`: đầu ra ĐẠT của bước 6 (thu hồi cả cây trên chính máy
  Windows đó, đúng kit này, cùng HEAD và tree với log, xong trước khi log bắt đầu; tài liệu mục 7); thiếu hay không
  đạt ⇒ không báo số nào [tree.gate].
  Thêm `--allow-fake` để đọc log `fake=1` (dữ liệu giả của `run.py --fake`): mỗi dòng máy đọc thành `FAKE <dòng>` với
  mọi `=` đổi thành `: ` (không token `VERDICT=` nào) và mã thoát = mã gốc + 7 (7 hay 8), không bao giờ 0.

Mã thoát: 2 log sai (ô E, hay lỗi nội bộ: không bao giờ 0/1); 1 số tất định lệch giữa các vòng (ô D) hay thước đo
không đạt; 0 còn lại.

TÁI DÙNG KIT LINUX (chống lệch). Phần dùng chung với `changes/WP-PATH-perf/parse.py` (tách trường và kiểu/miền của dòng
`PATHM`, bảng `SCHEMA` của năm loại dòng `PATHM`, hằng đăng ký `PATH_ROUNDS`, `PATH_FRAMES`, `HIT_PATHS`, `HIT_CLOSED`,
`MISS_CASES`, `BURSTS`, `BURST_SCALES`, `LOAD`, `MIN_CLEAN_PATH`, dải thước đo `GAUGE_BANDS`, số học hữu tỉ, trung vị
`stats`, kiểm chuỗi khung `_frames_of`) được IMPORT từ chính tệp đó, không chép. Trước khi
import, parser so SHA-256 của tệp (CRLF đổi LF) với `LINUX_PARSE_SHA256` ghim dưới; khác ⇒ PARSE_ERROR [kit.linux], mã
2: mọi sửa ở kit Linux buộc người sửa xem lại phần dùng chung ở đây rồi ghim lại (test `test_linux_parser_pin`).
Băm này cũng nằm ở `RTX_META linux_parse=` của mọi log và phải khớp [meta.linux]. Phần riêng của đường Windows (dòng
`PATHG`, ảnh chụp CPU của Windows, metadata, lịch ba cấu hình MSAA) viết ở đây, mã ô của phần `PATHM` giữ đúng tên ô
của kit Linux để đối chiếu.

ĐỊNH DANH GPU (thiết kế của PM sau mục 1, 2 của Codex pathb9rtx-r2; nguyên tắc: không tuyên bố điều không kiểm được).
Định danh của lượt = TÊN adapter do CHÍNH các bộ vẽ đang đo báo (`OffscreenRenderer::adapter_name`, API công khai duy
nhất của bộ vẽ về adapter), ở MỌI bộ vẽ có tên: bộ vẽ của ADAPTER_CHECK, của mỗi lần chạy `path` (phần hit/miss/reject)
và của mỗi lần chạy `path-gpu`. Kiểm: tên chứa `expect_adapter` [adapter.expect], không phải adapter phần mềm
[adapter.software], mọi bộ vẽ báo CÙNG một tên [adapter.stable], hai lượt cùng tên [adapter.pair]. Backend KHÔNG xác minh:
mọi dòng ghi `backend=unverified` [adapter.backend]; dòng VERDICT ghi `backend=unverified`. Phần burst tạo bộ vẽ riêng
trong `headless::run`, không có đường lấy tên qua API công khai: mỗi kịch bản một dòng `PATHG burst ...
adapter=unverified` [adapter.burst]; phần đó KHÔNG phải bằng chứng định danh và không dùng cho kết luận về GPU
(`burst_identity=none`). Hai adapter cùng tên (khác backend, hay hai card giống nhau) không phân biệt được: giới hạn đã
nêu ở `changes/WP-PATH-perf-rtx.md` mục 7, không giả vờ kiểm.

THƯỚC ĐO TẢI NỀN. 7.1: vòng sạch khi `tải_ngoài < 1,0` (lõi). Cùng công thức, nguồn số Windows (`run.py`):
tải_ngoài = (Δbusy − Δcây) · 100 / Δwall_ns, busy = kernel + user − idle của `GetSystemTimes` (100 ns), cây = CPU của
driver + CPU của các lần chạy đã xong trong vòng. Nguồn số mới nên phải qua thước đo (`--gauge`, k = 0 1 2 2 1 0 tiến
trình bận, dải `GAUGE_BANDS` của kit Linux) và `--verdict` đòi log thước đo ĐẠT trên cùng máy, cùng kit [gauge.pass].

SỐ LIỆU (một lượt; `--verdict` in số của từng lượt, cạnh nhau). Mẫu của một khoá ở vòng r chỉ khi vòng r sạch
(`tải_ngoài < 1,0`, như 7.1) và mẫu của vòng hợp lệ [gpu.valid]. Mỗi khoá: `used` = vòng dùng được / 5, `n`, p50/p95/p99
hạng gần nhất của MỌI mẫu GPU từng khung của các vòng dùng được (khoá GPU tuyệt đối), trung vị/nhỏ nhất/lớn nhất của số
theo vòng, `det` = có ô D. Hàng: `ĐỦ_3_VÒNG` khi mọi khoá ≥ 3 vòng dùng được và không ô D, không thì `THIẾU_VÒNG`; đây
là tình trạng số liệu, không phải kết luận.

| hàng | nguồn | khoá | số theo vòng |
|---|---|---|---|
| `gpu_chart_10k` | bảng mục 7: "GPU: biểu đồ 10.000 đoạn ≤ 0,5 ms (1080p, RTX)"; 7.1: tiêu chí đăng ký 2026-12-22 cho `Off:H3` | `Off:H3`, `Off:H3-blank` | p50 GPU của cảnh `H3` (chỉ nét biểu đồ, 1920 × 1080 px); Δ = p50 `H3` − p50 `blank` cùng vòng (chỉ số liệu: hai cảnh đo ở các khung riêng, Δ KHÔNG phải cận của chi phí nét) |
| `gpu_chart_10k_msaa` | 7.1 "Chưa đo ở b9": GPU path ở `X4`/`Auto` | `X4`, `Auto` × `H3`, `H3-blank` | như trên |
| `gpu_path_modes` | 7.1 "Chưa đo ở b9": GPU path ở Off/X4/Auto | ba cấu hình × `blank`, `H1`, `H2`, `H1-blank`, `H2-blank` | như trên |
| `cpu_path_modes` | CPU trên máy dev, KHÔNG phải số đăng ký của home1 | ba cấu hình × `hit:H1..H3` (Δ`encode` so nền), `miss:stroke1k`, `miss:stroke10k` ((Δ`encode` miss − hit) / đoạn) | như kit Linux |

Các hàng CPU đăng ký của 7.1 (`hit_cpu_per_vertex`, `miss_stroke_per_segment`, `ns_le_u`, `acount`, I-P11) gắn với home1
(1 đơn vị công = 1 ns release home1, probe `cfg(test)` của kit Linux) nên KHÔNG kết luận ở đây, kể cả "tham khảo".
"""

import datetime
import hashlib
import importlib.util
import os
import re
import statistics
import sys
from fractions import Fraction

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gpulock as G  # noqa: E402
import kitlib as K  # noqa: E402
import provenance as PV  # noqa: E402

LINUX_PARSE_PATH = os.path.normpath(os.path.join(K.HERE, "..", "WP-PATH-perf", "parse.py"))
# SHA-256 (CRLF đổi LF) của `changes/WP-PATH-perf/parse.py` mà phần dùng chung ở đây đã được đối chiếu.
LINUX_PARSE_SHA256 = "5c2ddb6defb188941c4dd2b6617b2016fbea10f1402cbf78b9f01182c069b24c"


class KitError(Exception):
    """Kit Linux lệch ghim hay hằng đăng ký lệch giữa hai kit."""


def load_linux():
    digest = K.file_sha256(LINUX_PARSE_PATH)
    if digest != LINUX_PARSE_SHA256:
        raise KitError(f"{LINUX_PARSE_PATH}: SHA-256 {digest} khác bản đã ghim {LINUX_PARSE_SHA256}: phần dùng chung "
                       f"phải được đối chiếu lại rồi mới ghim băm mới [kit.linux]")
    spec = importlib.util.spec_from_file_location("wp_path_perf_parse_linux", LINUX_PARSE_PATH)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    if (mod.PATH_ROUNDS, mod.PATH_FRAMES) != (K.ROUNDS, K.FRAMES):
        raise KitError(f"hằng đăng ký lệch: kit Linux {mod.PATH_ROUNDS} vòng, {mod.PATH_FRAMES} khung; kitlib "
                       f"{K.ROUNDS}, {K.FRAMES} [kit.linux]")
    return mod


try:
    L = load_linux()
    LINUX_ERROR = None
except (KitError, OSError) as _e:  # báo ở `main`, không làm hỏng import của test
    L = None
    LINUX_ERROR = str(_e)

if L is not None:
    DataError = L.DataError
    Q, num = L.Q, L.num
else:  # pragma: no cover - chỉ để `main` in được lỗi kit
    class DataError(Exception):
        pass

GPU_WARMUP, GPU_FRAMES, GPU_DRAIN = 5, 200, 8  # `GRADIENT_WARMUP`, `GRADIENT_FRAMES`, `GRADIENT_DRAIN` của frame_report
GPU_SIZE = (1920, 1080)
GPU_SCALE = Fraction(3, 2)
GPU_PATHS = {"blank": 0, "H1": 100, "H2": 1, "H3": 1}
ROWS = ["gpu_chart_10k", "gpu_chart_10k_msaa", "gpu_path_modes", "cpu_path_modes"]
# Nhãn của số liệu mà 7.1 chưa đăng ký tiêu chí áp dụng được (xem đầu tệp).
UNREGISTERED = "CHƯA_ĐĂNG_KÝ"
# Tình trạng số liệu của một hàng (không phải kết luận): mọi khoá ≥ 3 vòng dùng được và không ô D, hay không.
DATA_OK, DATA_SHORT = "ĐỦ_3_VÒNG", "THIẾU_VÒNG"
# Hàng có tiêu chí ĐÃ ĐĂNG KÝ áp dụng được cho log của kit này. Thêm hàng vào đây cần PM đăng ký tiêu chí ở
# `changes/WP-PATH.md` TRƯỚC lượt đo, không đặt trong parser.
CONCLUDED_ROWS = ["gpu_chart_10k"]
# `gpu_chart_10k` (7.1, đăng ký 2026-12-22): trung vị p50 GPU của khoá `Off:H3` qua các vòng dùng được, ≤ 0,5 ms.
CHART_KEY = ("Off", "H3", False)
CHART_LIMIT_NS = 500_000
PASS, FAIL, INSUFFICIENT = "ĐẠT", "KHÔNG_ĐẠT", "CHƯA_ĐỦ_DỮ_LIỆU"
# Phạm vi của `tree_clean` in kèm ở báo cáo (mục 4 của Codex pathb9rtx-r8; tài liệu mục 7): cam kết được thu hẹp.
TREE_CLEAN_SCOPE = ("chỉ nguồn git theo dõi khớp HEAD; không gồm cấu hình Cargo bị Git bỏ qua hay ngoài cây, "
                    "biến môi trường CARGO_*/RUSTFLAGS")
TREE_SLACK = 1_000_000  # 0,1 s CPU (100 ns): sai số làm tròn theo tick giữa bộ đếm hệ thống và bộ đếm tiến trình
ROUND_GAP_NS = 120 * 10**9
FAKE_EXIT = 7
HEX40 = re.compile(r"[0-9a-f]{40}")
HEX64 = re.compile(r"[0-9a-f]{64}")
# Giờ UTC của `started`/`ended`: driver ghi tới micro giây (mục 6 của Codex pathb9rtx-r3); log cũ ghi tới giây vẫn đọc
# được, nhưng giờ tới giây là một khoảng [t, t + 1 s) và được so thận trọng (`iso_bounds`).
ISO = re.compile(r"([0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2})(\.[0-9]{6})?Z")

CROSS_RULES = {
    # Kit và metadata (E: log sai, lượt không dùng; V: điều kiện của kết luận hai lượt).
    "kit.linux": ("E", "parse.py của kit Linux đúng bản đã ghim; hằng số vòng/khung trùng kitlib"),
    "meta.line": ("E", "đúng một dòng RTX_META, là dòng đầu, đủ trường, đúng kiểu"),
    "meta.kind": ("E", "kind = measure (--run/--verdict) hay gauge (--gauge); run = P1/P2 hay G"),
    "meta.kit": ("E", "kit = băm kit của chính parser này (các tệp KIT_FILES cạnh parse.py)"),
    "meta.linux": ("E", "linux_parse = LINUX_PARSE_SHA256"),
    "meta.real": ("E", "fake = 0 và counters = windows (dữ liệu giả hay bộ đếm tổng hợp chỉ đọc với --allow-fake, không "
                       "bao giờ mã 0)"),
    "meta.head": ("E", "lượt thật: head, tree là SHA 40 hex, tree_clean = 1 (cây sạch toàn bộ theo git), rustc "
                       "(`rustc -Vv`), cargo (`cargo -V`) khác `-`; measure: workload (mọi nguồn định nghĩa workload), "
                       "bin là SHA-256"),
    "meta.registered": ("E", "measure: rounds = 5, frames = 60, modes = Off,X4,Auto, seconds = -; gauge: rounds = 6, "
                             "seconds là số"),
    "meta.power": ("E", "ac_power ≠ 0 (không chạy pin)"),
    "meta.lock": ("E", "measure: lock_tag ≠ `-` ⇒ lock_tag đúng dạng `gpu-<tên> HH:MM:SS pid=<pid>` của gpu-run.sh và "
                       "lock (nội dung tệp khoá) = lock_tag; lượt thật cần lock_tag ≠ `-`; gauge: lock = lock_tag = `-`"),
    "lock.held": ("E", "lock_tag ≠ `-` ⇒ LOCK_CHECK start (sau OTHERS_START, trước vòng đầu), round<r> sau ảnh chụp done "
                       "của mỗi vòng r, end (sau OTHERS_END), đúng thứ tự, tag = lock_tag; lock_tag = `-` ⇒ không có "
                       "LOCK_CHECK"),
    "meta.pair": ("V", "hai lượt P1, P2 cùng head, tree, kit, linux_parse, workload, bin, host, os, cpu, ncpu, rustc, "
                       "cargo, expect_adapter, fake"),
    "run.distinct": ("V", "hai lượt khác tệp, khác nội dung, khác giờ bắt đầu, khác ảnh chụp đầu"),
    "run.overlap": ("V", "khoảng [started, ended] của P1 và P2 không chồng nhau (hai driver không chạy cùng lúc, kể cả "
                         "trong cùng một lần gpu-run.sh); giờ tới micro giây, chạm nhau (ended = started) không tính "
                         "là chồng; giờ tới giây (log cũ) là khoảng [t, t + 1 s), chồng nếu CÓ THỂ chồng"),
    "adapter.pair": ("V", "hai lượt cùng tên adapter (tên do bộ vẽ báo; backend và driver không xác minh)"),
    "gauge.pair": ("V", "log thước đo cùng host, cpu, ncpu, kit với hai lượt"),
    "gauge.order": ("V", "thước đo kết thúc trước khi P1 và P2 bắt đầu (trình tự 3.2-3.4: thước đo xong rồi mới đo); chạm "
                         "nhau tới micro giây được nhận; giờ tới giây (log cũ) là khoảng [t, t + 1 s), từ chối "
                         "nếu CÓ THỂ chồng"),
    "gauge.pass": ("V", "thước đo GAUGE=PASS (mọi vòng trong dải) mới báo số liệu hai lượt"),
    "tree.gate": ("V", "cổng chấp nhận: log thật chỉ được báo số khi có `--tree-check` là đầu ra đạt của bước 6 trên win32: "
                       "đúng băm kit, đủ mọi dòng TREE_CHECK theo kitlib.TREE_CHECK_NAMES đều ok, TREE_CHECK_ALL ok, rồi "
                       "LEFTOVER_ALL none; các giờ theo đúng thứ tự; cùng HEAD, tree, host, os, python với log và cả hai lệnh "
                       "xong trước khi log bắt đầu"),
    # Cấu trúc log của driver.
    "log.stray": ("E", "ngoài khối stdout của một lần chạy chỉ có dòng của driver; dòng là UTF-8; STDERR theo sau "
                       "RUN_END của đúng lần chạy, đúng số stderr_lines"),
    "log.schema": ("E", "mỗi dòng máy đọc đúng dạng, đủ trường, không thừa, không lặp, đúng kiểu và miền (SCHEMAS)"),
    "log.missing": ("E", "mỗi vòng, mỗi cấu hình đủ dòng của mọi khoá PATHM (hit 4 cảnh, miss 3 ca × 2 khối, reject, "
                         "bsum B1..B3 × đợt 0, 1), không lặp"),
    "run.order": ("E", "vòng 0..N−1 liền; trong vòng đúng lịch kitlib.schedule (MSAA xoay theo vòng, path rồi path-gpu)"),
    "run.exit": ("E", "mọi lần chạy exit = 0, không quá hạn"),
    "run.hash": ("E", "stdout giữa đầu phần và RUN_END khớp stdout_lines, final_newline, stdout_sha256"),
    "run.skipped": ("E", "không dòng SKIPPED trong stdout (không adapter là không đo)"),
    "run.done": ("E", "path: một PATHG config, dòng PATHM chỉ trước `PATHM done`, kết thúc bằng nó; path-gpu: một "
                      "PATHG config đầu, kết thúc bằng `PATHG done`, không PATHM"),
    "run.others": ("E", "đúng một OTHERS_START trước vòng đầu, một OTHERS_END sau vòng cuối, cả hai = 0"),
    "run.end": ("E", "dòng cuối là `RTX_END status=ok ended=<giờ UTC>` (refused/failed: lượt không dùng); ended không "
                     "chắc chắn trước started"),
    "run.adapter_check": ("E", "measure: khối ADAPTER_CHECK đầu log, exit = 0, có PATHG config rồi `PATHG done`, khớp "
                               "stdout_sha256"),
    # Adapter (yêu cầu 2 của issue #177: không đo bằng adapter phần mềm).
    # Định danh = TÊN adapter do chính bộ vẽ báo (xem đầu tệp); không có truy vấn adapter độc lập.
    "adapter.software": ("E", "tên adapter do bộ vẽ báo không phải adapter phần mềm (WARP, llvmpipe, lavapipe...); "
                              "software_flag = 0"),
    "adapter.expect": ("E", "tên adapter do bộ vẽ báo chứa expect_adapter (không phân biệt hoa thường)"),
    "adapter.backend": ("E", "backend = unverified ở mọi dòng PATHG config và PATHG burst: bộ vẽ không cho backend qua "
                             "API công khai, giá trị khác là tuyên bố không kiểm được"),
    "adapter.stable": ("E", "mọi bộ vẽ có tên (ADAPTER_CHECK, mỗi lần chạy path và path-gpu) báo cùng một tên adapter"),
    "adapter.burst": ("E", "lần chạy path: đúng một dòng PATHG burst cho mỗi kịch bản B1..B3, theo thứ tự, adapter = "
                           "unverified (bộ vẽ của headless::run không có tên qua API công khai: phần burst không có bằng "
                           "chứng định danh); path-gpu: không có dòng PATHG burst"),
    "adapter.header": ("E", "dòng `## path ...` của lần chạy path ghi đúng tên adapter của PATHG config"),
    "config.mode": ("E", "PATHG config: mode = kind của lần chạy, msaa = cấu hình của lần chạy"),
    # PATHM (mã ô như kit Linux).
    "fr.round": ("E", "round của hit/miss/reject = vòng ngoài"),
    "fr.order": ("E", "thứ tự cảnh hit xoay, thứ tự khối miss/hit đảo theo vòng"),
    "fr.frames": ("E", "frames của hit/miss/reject = 60"),
    "hit.paths": ("E", "paths của hit = số path đăng ký của cảnh"),
    "hit.verts": ("E", "verts của hit = V dạng đóng đăng ký (`-` ở H3)"),
    "miss.lines": ("E", "lines = số đoạn đăng ký của ca"),
    "miss.segments": ("E", "segments = lines + 1"),
    "miss.errors": ("E", "budget_errors ≤ errors ≤ frames"),
    "miss.dropped": ("E", "dropped ≤ frames"),
    "reject.paths": ("E", "paths của reject = 10"),
    "reject.errors": ("E", "budget_errors ≤ errors ≤ frames"),
    "reject.dropped": ("E", "dropped ≤ frames · paths"),
    "bframe.scale": ("E", "scale của bframe = scale đăng ký của kịch bản (B3 = 2)"),
    "bframe.burst": ("E", "mỗi bframe có bsum cùng (kịch bản, đợt), đợt ∈ {0, 1}"),
    "bframe.frames": ("E", "khung 1..N liền, N = frames của bsum, khung N hết hoãn, khung trước còn hoãn"),
    "bframe.counts": ("E", "deferred ≤ paths, dropped ≤ paths"),
    "bsum.paths": ("E", "paths của bsum = số path đăng ký"),
    "hit.det": ("D", "theo cấu hình: Δinstance_bytes, paths, verts, Δbuffers của hit giống mọi vòng"),
    "miss.det": ("D", "theo cấu hình: phân loại từ chối/sạch của miss giống mọi vòng"),
    "reject.det": ("D", "theo cấu hình: (paths, frames, errors, budget_errors, dropped) của reject giống mọi vòng"),
    "bframe.det": ("D", "theo cấu hình: Σdeferred, Σdropped của đợt 1 giống mọi vòng"),
    "bsum.det": ("D", "theo cấu hình: (frames, app_requested) của đợt 1 giống mọi vòng"),
    # PATHG gpu.
    "gpu.round": ("E", "round của PATHG gpu = vòng ngoài; msaa = cấu hình của lần chạy"),
    "gpu.order": ("E", "bốn cảnh blank, H1, H2, H3 mỗi vòng, thứ tự xoay theo vòng (kitlib.gpu_scene_order)"),
    "gpu.size": ("E", "width × height = 1920 × 1080, scale = 1,5"),
    "gpu.frames": ("E", "warmup = 5, frames = 200, samples ≤ frames, warmup_excluded ≤ warmup, drained ≤ 8"),
    "gpu.list": ("E", "gpu_ns có đúng `samples` số (`-` ⇔ samples = 0)"),
    "gpu.stats": ("E", "gpu_p50_ns, gpu_min_ns, gpu_max_ns = p50 (hạng gần nhất, như Percentiles), min, max của gpu_ns"),
    "gpu.paths": ("E", "paths = số path của cảnh (blank 0, H1 100, H2 1, H3 1)"),
    "gpu.passes": ("E", "passes ≥ 1"),
    "gpu.counts": ("E", "skipped_frames, degraded_frames ≤ frames"),
    "gpu.valid": ("I", "mẫu của vòng chỉ khi samples = frames và skipped, degraded, samples_dropped, untimed_passes, "
                       "paths_dropped đều 0"),
    "gpu.det": ("D", "theo (cấu hình, cảnh): paths, primitives, batches, passes, instance_bytes giống mọi vòng"),
    # Ảnh chụp CPU (thước đo tải nền).
    "snap.line": ("E", "dòng `== round r start|done` đủ trường uint, kernel ≥ idle"),
    "snap.order": ("E", "mỗi vòng một start rồi một done bao các lần chạy; wall tăng; bộ đếm không giảm"),
    "snap.ncpu": ("E", "ncpu của ảnh chụp = ncpu của RTX_META"),
    "snap.cpus": ("E", "Δ(kernel + user) · 100 / Δwall_ns trong ncpu ± 2 %"),
    "snap.tree": ("E", "Δself + Δchildren ≤ Δbusy + 0,1 s"),
    "snap.children": ("E", "Δchildren của vòng = Σ cpu của RUN_END trong vòng"),
    "snap.gap": ("E", "khoảng giữa done của vòng r và start của vòng r + 1 ≤ 120 s"),
    # Thước đo.
    "gauge.k": ("E", "dòng spinners trước start của mỗi vòng, k = 0 1 2 2 1 0"),
    "gauge.busy": ("E", "mỗi vòng thước đo đúng một lần chạy busy, stdout một dòng `BUSY seconds=… loops=… "
                        "elapsed_ns=…`"),
    "gauge.seconds": ("E", "seconds của BUSY = seconds của RTX_META; lượt thật: seconds = 10 (GAUGE_SECONDS đăng ký, "
                           "không dung sai)"),
    "gauge.timeout": ("E", "lần chạy busy không quá hạn: RUN_END timeout = 0"),
    "gauge.elapsed": ("E", "thời gian thực tế: S ≤ elapsed_ns của BUSY ≤ S + 0,5 s, elapsed_ns ≤ wall_ns của RUN_END "
                           "≤ S + 5 s (S = seconds)"),
}

KV_LINE = re.compile(r"^(PATHM|PATHG) (\w+)((?: \S+=\S*)+)$")
SNAP = re.compile(r"^== round ([0-9]+) (start|done) (.*)$")
SPIN = re.compile(r"^== round ([0-9]+) spinners ([0-9]+)$")
HEAD = re.compile(r"^=== round ([0-9]+) run ([0-9]+) mode (\S+) kind (\S+) argv=(\S+)$")
PATH_TITLE = re.compile(r"^## path \(WP-PATH b9\): .*, adapter (.*)$")
BUSY = re.compile(r"^BUSY seconds=([0-9]+(?:\.[0-9]+)?) loops=([0-9]+) elapsed_ns=([0-9]+)$")
# Giới hạn kiểm thời gian thực tế của một lần chạy busy [gauge.elapsed] (giới hạn hợp lệ của log, không phải tiêu chí
# nghiệm thu; đăng ký không có dung sai): vòng bận dừng ở lần đọc đồng hồ đầu tiên ≥ S, nên vượt S chỉ bằng một vòng
# lặp cộng thời gian bị lập lịch ra ngoài; driver đo thêm phần khởi động Python của tiến trình con.
BUSY_OVERRUN_NS = 500_000_000
BUSY_WALL_SLACK_NS = 5 * 10**9
OTHERS_LINE = re.compile(r"^OTHERS_(START|END)=([0-9]+) names=(\S+)$")
# Thẻ khoá của `pm/tools/gpu-run.sh` (`MACON_GPU_LOCK_TAG`): đúng biểu thức mà driver kiểm (`gpulock.TAG`).
LOCK_TAG = G.TAG
SNAP_FIELDS = ["wall_ns", "idle", "kernel", "user", "self", "children", "ncpu"]
# Giá trị của trường định danh mà frame_report không lấy được từ bộ vẽ (backend; tên adapter của phần burst).
UNVERIFIED = "unverified"

_RUN = {"fake": False, "tree_check": None}


def fail(path, n, reason, rule=None):
    raise DataError(f"{path}:{n}: {reason}" + (f" [{rule}]" if rule else ""))


def _enc(text):
    try:
        return K.dec(text)
    except (ValueError, UnicodeDecodeError) as e:
        raise ValueError(f"không phải giá trị mã hoá: {e}") from e


def _hex(pattern, dash=False):
    def check(text):
        if dash and text == "-":
            return None
        if not pattern.fullmatch(text):
            raise ValueError("sai dạng SHA")
        return text
    return check


def _ns_list(text):
    if text == "-":
        return []
    items = text.split(",")
    if not all(re.fullmatch(r"[0-9]+", x) for x in items):
        raise ValueError("cần danh sách số nguyên không âm cách nhau bởi dấu phẩy")
    return [int(x) for x in items]


def _int(text):
    if not re.fullmatch(r"-?[0-9]+", text):
        raise ValueError("cần số nguyên")
    return int(text)


def _seconds(text):
    if text == "-":
        return None
    value = L.decimal_value(text)
    if value == 0:
        raise ValueError("cần số dương")
    return value


def _iso(text):
    if not ISO.fullmatch(text):
        raise ValueError("cần giờ UTC dạng YYYY-MM-DDTHH:MM:SS.ffffffZ (hay YYYY-MM-DDTHH:MM:SSZ của log cũ)")
    iso_bounds(text)
    return text


def iso_bounds(text):
    """`(sớm nhất, muộn nhất)` của thời điểm thật mà giờ `text` ghi: tới micro giây ⇒ hai đầu bằng nhau; tới giây (log
    cũ) ⇒ `[t, t + 1 s − 1 µs]`. Ngày giờ không có thật ⇒ `ValueError`."""
    m = ISO.fullmatch(text)
    t = datetime.datetime.strptime(m.group(1), "%Y-%m-%dT%H:%M:%S")
    if m.group(2):
        t += datetime.timedelta(microseconds=int(m.group(2)[1:]))
        return t, t
    return t, t + datetime.timedelta(seconds=1) - datetime.timedelta(microseconds=1)


def may_overlap(a, b):
    """Hai lượt `(started, ended)` CÓ THỂ chạy chồng nhau không: có thời điểm thật của hai khoảng thoả bắt đầu của
    lượt này < kết thúc của lượt kia, theo cả hai chiều. Chạm nhau (ended = started, tới micro giây) không chồng."""
    (sa, ea), (sb, eb) = ((iso_bounds(s), iso_bounds(e)) for s, e in (a, b))
    return sa[0] < eb[1] and sb[0] < ea[1]


def ended_before(ended, started):
    """Giờ `ended` CHẮC CHẮN không sau giờ `started`: chạm nhau tới micro giây được nhận, giờ tới giây so thận trọng."""
    return iso_bounds(ended)[1] <= iso_bounds(started)[0]


def schemas():
    """Bảng trường của mọi dòng máy đọc: `SCHEMA` của kit Linux cho `PATHM`, phần riêng cho dòng của Windows."""
    u, pu, ud, pr, en, tx = L._uint, L._pint, L._uint_or_dash, L._preal, L._enum, L._text
    s = {k: v for k, v in L.SCHEMA.items() if k[0] == "PATHM"}
    s[("PATHG", "config")] = {"mode": en(K.KINDS), "msaa": en(K.MODES), "adapter": _enc, "backend": _enc,
                              "software_flag": en(["0", "1"])}
    s[("PATHG", "burst")] = {"scenario": en(L.HEADLESS_BURSTS), "adapter": _enc, "backend": _enc}
    s[("PATHG", "gpu")] = {"scene": en(K.GPU_SCENES), "msaa": en(K.MODES), "round": u, "width": pu, "height": pu,
                           "scale": pr, "warmup": pu, "frames": pu, "samples": u, "warmup_excluded": u, "drained": u,
                           "gpu_p50_ns": ud, "gpu_min_ns": ud, "gpu_max_ns": ud, "gpu_ns": _ns_list,
                           "cpu_p50_ns": ud, "paths": u, "primitives": u, "batches": u, "passes": u,
                           "instance_bytes": u, "skipped_frames": u, "degraded_frames": u, "samples_dropped": u,
                           "untimed_passes": u, "paths_dropped": u}
    s[("RTX_META", "")] = {"meta": en(["1"]), "kind": en(["measure", "gauge"]), "run": en(K.RUNS + ["G"]),
                           "rounds": pu, "modes": tx, "frames": tx, "seconds": _seconds, "head": _hex(HEX40, True),
                           "tree": _hex(HEX40, True), "tree_clean": en(["0", "1", "-"]), "kit": _hex(HEX64), "linux_parse": _hex(HEX64),
                           "workload": _hex(HEX64, True), "bin": _hex(HEX64, True),
                           "fake": en(["0", "1"]), "counters": en(["windows", "fake"]), "host": _enc, "os": _enc, "python": _enc, "cpu_name": _enc,
                           "ncpu": pu, "rustc": _enc, "cargo": _enc, "power_plan": _enc, "ac_power": en(["0", "1", "-"]),
                           "expect_adapter": _enc, "lock": _enc, "lock_tag": _enc, "target_dir": _enc,
                           "wgpu_backend": _enc, "started": _iso}
    s[("TREE_META", "")] = {"kit": _hex(HEX64), "head": _hex(HEX40), "tree": _hex(HEX40), "platform": tx,
                            "host": _enc, "os": _enc, "python": _enc, "started": _iso}
    s[("TREE_CHECK_ALL", "")] = {"platform": tx, "ended": _iso}
    s[("LEFTOVER_ALL", "")] = {"mark": tx, "left": u, "unclear": u, "total": pu, "unreadable": u, "platform": tx,
                               "started": _iso, "ended": _iso}
    s[("SNAP", "")] = {k: (pu if k == "ncpu" else u) for k in SNAP_FIELDS}
    s[("RUN_END", "")] = {"round": u, "run": u, "mode": en(K.MODES + ["-"]), "kind": en(K.KINDS + ["busy"]),
                          "exit": _int, "timeout": en(["0", "1"]), "cpu": u, "wall_ns": pu, "stdout_lines": u,
                          "final_newline": en(["0", "1"]), "stdout_sha256": _hex(HEX64), "stderr_lines": u}
    s[("STDERR", "")] = {"round": u, "run": u, "text": _enc}
    s[("NVSMI", "")] = {"phase": tx, "ok": en(["0", "1"]), "text": _enc}
    s[("ADAPTER_CHECK", "begin")] = {"argv": _enc}
    s[("ADAPTER_CHECK", "end")] = {"exit": _int, "stdout_sha256": _hex(HEX64)}
    s[("REFUSED", "")] = {"reason": _enc}
    s[("RTX_END", "")] = {"status": en(["ok", "refused", "failed"]), "ended": _iso}
    s[("LOCK_CHECK", "")] = {"phase": tx, "tag": _enc}
    return s


SCHEMAS = schemas() if L is not None else {}


def fields(path, n, source, section, text):
    """Trường của một dòng theo `SCHEMAS` (tách và kiểm bằng `parse_fields` của kit Linux)."""
    try:
        return L.parse_fields(path, n, source, section, text, SCHEMAS)
    except DataError as e:
        raise DataError(f"{e} [{'meta.line' if source == 'RTX_META' else 'log.schema'}]") from None


# --- Đọc log ---------------------------------------------------------------------------------------------------------


def read_lines(path):
    with open(path, "rb") as f:
        data = f.read()
    lines = data.split(b"\n")
    if lines and lines[-1] == b"":
        lines.pop()
    return data, lines


def text_of(path, n, raw, crlf=False):
    """Chữ của một dòng (byte đã tách ở `\\n`). `crlf`: dòng thuộc stdout của một tiến trình con (`frame_report`, `busy`),
    nơi kết thúc dòng có thể là CRLF (stdout văn bản trên Windows): bỏ MỘT `\\r` cuối khi PHÂN TÍCH nội dung; byte gốc
    (gồm `\\r`) vẫn là thứ được băm ở [run.hash]. Dòng của chính driver luôn LF (`Log` ghi nhị phân), không bỏ gì."""
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError:
        fail(path, n, "dòng không phải UTF-8", "log.stray")
    return text[:-1] if crlf and text.endswith("\r") else text


def read_log(path):
    """Tách log thô thành cấu trúc: metadata, khối kiểm adapter, các lần chạy (stdout nguyên byte), ảnh chụp, dòng
    phụ. Chỉ kiểm dạng từng dòng và ô cấu trúc [log.stray], [run.hash], [meta.line]."""
    data, lines = read_lines(path)
    log = {"path": path, "data": data, "meta": None, "adapter": None, "runs": [], "snaps": [], "spin": {},
           "others": {}, "nvsmi": [], "locks": [], "end": None, "refused": None, "eof": len(lines)}
    i = 0
    if not lines:
        fail(path, 1, "log rỗng", "meta.line")
    first = text_of(path, 1, lines[0])
    if not first.startswith("RTX_META "):
        fail(path, 1, "dòng đầu phải là RTX_META", "meta.line")
    log["meta"] = fields(path, 1, "RTX_META", "", first[len("RTX_META"):])
    i = 1
    while i < len(lines):
        n = i + 1
        text = text_of(path, n, lines[i])
        if log["end"] is not None:
            fail(path, n, "dòng sau RTX_END", "run.end")
        if text.startswith("RTX_META"):
            fail(path, n, "RTX_META lặp lại", "meta.line")
        if text.startswith("ADAPTER_CHECK begin "):
            if log["adapter"] is not None or log["runs"] or log["snaps"]:
                fail(path, n, "khối ADAPTER_CHECK lặp lại hay không ở đầu log", "run.adapter_check")
            begin = fields(path, n, "ADAPTER_CHECK", "begin", text[len("ADAPTER_CHECK begin"):])
            j = i + 1
            while j < len(lines) and not lines[j].startswith(b"ADAPTER_CHECK end "):
                j += 1
            if j == len(lines):
                fail(path, n, "khối ADAPTER_CHECK không có dòng end", "run.adapter_check")
            end = fields(path, j + 1, "ADAPTER_CHECK", "end", text_of(path, j + 1, lines[j])[len("ADAPTER_CHECK end"):])
            body = lines[i + 1:j]
            raw = b"".join(x + b"\n" for x in body)
            if hashlib.sha256(raw).hexdigest() != end["stdout_sha256"]:
                fail(path, j + 1, "stdout của ADAPTER_CHECK khác stdout_sha256", "run.adapter_check")
            log["adapter"] = {"line": n, "argv": begin["argv"], "exit": end["exit"],
                              "lines": [(i + 2 + k, text_of(path, i + 2 + k, x, True)) for k, x in enumerate(body)]}
            i = j + 1
            continue
        m = HEAD.match(text)
        if m:
            j = i + 1
            while j < len(lines) and not lines[j].startswith(b"RUN_END "):
                j += 1
            if j == len(lines):
                fail(path, n, "lần chạy không có dòng RUN_END (log bị cắt?)", "run.hash")
            end = fields(path, j + 1, "RUN_END", "", text_of(path, j + 1, lines[j])[len("RUN_END"):])
            body = lines[i + 1:j]
            raw = b"".join(x + b"\n" for x in body)
            if end["final_newline"] == "0":
                raw = raw[:-1]
            head = (int(m.group(1)), int(m.group(2)), m.group(3), m.group(4))
            if (end["round"], end["run"], end["mode"], end["kind"]) != head:
                fail(path, j + 1, f"RUN_END {end['round']}/{end['run']}/{end['mode']}/{end['kind']} khác đầu phần "
                                  f"{head}", "run.hash")
            if len(body) != end["stdout_lines"] or hashlib.sha256(raw).hexdigest() != end["stdout_sha256"]:
                fail(path, j + 1, f"stdout ({len(body)} dòng) khác stdout_lines={end['stdout_lines']} hay "
                                  f"stdout_sha256 (log bị sửa, cắt hay chèn?)", "run.hash")
            try:
                argv = K.dec(m.group(5))
            except (ValueError, UnicodeDecodeError):
                fail(path, n, "argv sai mã hoá", "log.schema")
            log["runs"].append({"line": n, "round": head[0], "run": head[1], "mode": head[2], "kind": head[3],
                                "argv": argv, "end": end, "end_line": j + 1, "stderr": [],
                                "lines": [(i + 2 + k, text_of(path, i + 2 + k, x, True)) for k, x in enumerate(body)],
                                "snap_index": len(log["snaps"])})
            i = j + 1
            continue
        m = SNAP.match(text)
        if m:
            f = fields(path, n, "SNAP", "", " " + m.group(3))
            if f["kernel"] < f["idle"]:
                fail(path, n, "kernel < idle (kernel của GetSystemTimes gồm idle)", "snap.line")
            log["snaps"].append({"line": n, "round": int(m.group(1)), "kind": m.group(2), **f,
                                 "run_count": len(log["runs"])})
            i += 1
            continue
        m = SPIN.match(text)
        if m:
            r = int(m.group(1))
            if r in log["spin"]:
                fail(path, n, f"vòng {r}: dòng spinners lặp lại", "gauge.k")
            log["spin"][r] = (int(m.group(2)), n, len(log["snaps"]))
            i += 1
            continue
        m = OTHERS_LINE.match(text)
        if m:
            log["others"].setdefault(m.group(1), []).append((n, int(m.group(2)), m.group(3), len(log["snaps"])))
            i += 1
            continue
        for source in ("STDERR", "NVSMI", "LOCK_CHECK", "REFUSED", "RTX_END"):
            if text.startswith(source + " "):
                f = fields(path, n, source, "", text[len(source):])
                if source == "STDERR":
                    if not log["runs"] or (log["runs"][-1]["round"], log["runs"][-1]["run"]) != (f["round"], f["run"]):
                        fail(path, n, "STDERR không theo sau RUN_END của đúng lần chạy", "log.stray")
                    log["runs"][-1]["stderr"].append(f["text"])
                elif source == "NVSMI":
                    log["nvsmi"].append((n, f))
                elif source == "LOCK_CHECK":
                    log["locks"].append({"line": n, "phase": f["phase"], "tag": f["tag"], "snaps": len(log["snaps"])})
                elif source == "REFUSED":
                    log["refused"] = (n, f["reason"])
                else:
                    log["end"] = (n, f["status"], f["ended"])
                break
        else:
            fail(path, n, f"dòng lạ ngoài khối stdout: {text[:80]!r}", "log.stray")
        i += 1
    for run in log["runs"]:
        if len(run["stderr"]) != run["end"]["stderr_lines"]:
            fail(path, run["end_line"], f"stderr_lines={run['end']['stderr_lines']} khác số dòng STDERR "
                                        f"{len(run['stderr'])}", "log.stray")
    return log


# --- Kiểm metadata ---------------------------------------------------------------------------------------------------


def check_meta(log, kind):
    path, m = log["path"], log["meta"]
    if m["kind"] != kind or (kind == "measure") != (m["run"] in K.RUNS):
        fail(path, 1, f"kind={m['kind']} run={m['run']}, cần kind={kind}", "meta.kind")
    if m["kit"] != K.kit_hash():
        fail(path, 1, f"kit={m['kit']} khác băm kit của parser này {K.kit_hash()}: đọc bằng parse.py của đúng kit đã "
                      f"đo", "meta.kit")
    if m["linux_parse"] != LINUX_PARSE_SHA256:
        fail(path, 1, f"linux_parse={m['linux_parse']} khác bản ghim {LINUX_PARSE_SHA256}", "meta.linux")
    if m["fake"] == "0" and m["counters"] != "windows":
        fail(path, 1, f"lượt thật với counters={m['counters']} (bộ đếm tổng hợp của --fake-counters): không phải số đo",
             "meta.real")
    if m["fake"] == "1" and not _RUN["allow_fake"]:
        fail(path, 1, "log dữ liệu giả (fake=1): chỉ đọc với --allow-fake, không phải số đo", "meta.real")
    if m["fake"] == "1":
        _RUN["fake"] = True
    if kind == "measure":
        if (m["rounds"], m["frames"], m["modes"], m["seconds"]) != (K.ROUNDS, str(K.FRAMES), ",".join(K.MODES), None):
            fail(path, 1, f"rounds={m['rounds']} frames={m['frames']} modes={m['modes']} seconds={m['seconds']} khác "
                          f"đăng ký ({K.ROUNDS}, {K.FRAMES}, {','.join(K.MODES)}, -)", "meta.registered")
    else:
        if m["rounds"] != len(K.GAUGE_SPINNERS) or m["seconds"] is None:
            fail(path, 1, f"rounds={m['rounds']} seconds={m['seconds']}, thước đo cần {len(K.GAUGE_SPINNERS)} vòng và "
                          f"thời lượng", "meta.registered")
        if m["fake"] == "0" and m["seconds"] != K.GAUGE_SECONDS:
            fail(path, 1, f"seconds={float(m['seconds']):g}, thước đo thật cần đúng {K.GAUGE_SECONDS} s (đăng ký, không "
                          f"dung sai)", "gauge.seconds")
    if m["fake"] == "0":
        if None in (m["head"], m["tree"]) or m["tree_clean"] != "1" or "" in (m["rustc"], m["cargo"]) or \
                (kind == "measure" and None in (m["workload"], m["bin"])):
            fail(path, 1, "lượt thật cần head, tree, tree_clean=1, rustc, cargo và SHA-256 của workload, tệp chạy",
                 "meta.head")
        if kind == "measure" and m["lock_tag"] == "":
            fail(path, 1, "lượt thật không chạy trong khoá gpu.lock của gpu-run.sh (lock_tag=-)", "meta.lock")
    if kind == "gauge" and (m["lock"], m["lock_tag"]) != ("", ""):
        fail(path, 1, "thước đo không giữ khoá GPU: cần lock=- lock_tag=-", "meta.lock")
    if m["lock_tag"] != "":
        if not LOCK_TAG.fullmatch(m["lock_tag"]):
            fail(path, 1, f"lock_tag={m['lock_tag']!r} không có dạng `gpu-<tên> HH:MM:SS pid=<pid>` của gpu-run.sh",
                 "meta.lock")
        if m["lock"] != m["lock_tag"]:
            fail(path, 1, f"tệp khoá ghi {m['lock']!r}, khác thẻ của lượt {m['lock_tag']!r}", "meta.lock")
    if m["ac_power"] == "0":
        fail(path, 1, "máy chạy pin (ac_power=0): lượt không dùng", "meta.power")


def check_frame(log, want):
    """[run.others], [run.end]."""
    path = log["path"]
    if log["end"] is None:
        fail(path, log["eof"], "thiếu dòng RTX_END (log bị cắt?)", "run.end")
    if log["end"][1] != "ok":
        reason = f", lý do: {log['refused'][1]}" if log["refused"] else ""
        fail(path, log["end"][0], f"RTX_END status={log['end'][1]}{reason}: lượt không dùng", "run.end")
    if iso_bounds(log["end"][2])[1] < iso_bounds(log["meta"]["started"])[0]:
        fail(path, log["end"][0], f"ended={log['end'][2]} trước started={log['meta']['started']}", "run.end")
    first = log["snaps"][0]["line"] if log["snaps"] else log["eof"]
    last = log["snaps"][-1]["line"] if log["snaps"] else 0
    for kind in ("START", "END"):
        rows = log["others"].get(kind, [])
        if len(rows) != 1:
            fail(path, rows[1][0] if len(rows) > 1 else log["eof"], f"cần đúng một OTHERS_{kind}", "run.others")
        n, value, names, _ = rows[0]
        if (kind == "START" and n > first) or (kind == "END" and n < last):
            fail(path, n, f"OTHERS_{kind} sai chỗ (START trước vòng đầu, END sau vòng cuối)", "run.others")
        if value != 0:
            fail(path, n, f"OTHERS_{kind}={value} ({names}): có tiến trình build/bench khác ⇒ lượt không dùng (7.1 "
                          f"Máy)", "run.others")
    if len(log["snaps"]) != 2 * want:
        fail(path, log["eof"], f"{len(log['snaps'])} dòng ảnh chụp, cần {2 * want}", "snap.order")


def check_lock_checks(log, rounds):
    """[lock.held]: driver đọc lại tệp khoá trước vòng đầu, sau mỗi vòng và cuối lượt; mọi lần phải còn đúng thẻ của
    lượt (khoá không bị xoá hay ghi đè bởi một gpu-run.sh/driver khác giữa lượt)."""
    path, tag, checks = log["path"], log["meta"]["lock_tag"], log["locks"]
    if tag == "":
        if checks:
            fail(path, checks[0]["line"], "LOCK_CHECK trong lượt không giữ khoá (lock_tag=-)", "lock.held")
        return
    want = [("start", 0)] + [(f"round{r}", 2 * r + 2) for r in range(rounds)] + [("end", 2 * rounds)]
    got = [(c["phase"], c["snaps"]) for c in checks]
    if got != want:
        fail(path, checks[0]["line"] if checks else log["eof"], f"LOCK_CHECK (pha, số ảnh chụp trước đó) {got}, cần "
                                                                 f"{want}", "lock.held")
    start_line, end_line = log["others"]["START"][0][0], log["others"]["END"][0][0]
    if checks[0]["line"] < start_line or any(c["line"] > end_line for c in checks[:-1]) or \
            checks[-1]["line"] < end_line:
        fail(path, checks[0]["line"], "LOCK_CHECK start phải sau OTHERS_START, round<r> trước OTHERS_END, end sau "
                                      "OTHERS_END", "lock.held")
    for c in checks:
        if c["tag"] != tag:
            fail(path, c["line"], f"LOCK_CHECK {c['phase']}: tệp khoá ghi {c['tag']!r}, khác lock_tag {tag!r} (khoá "
                                  f"đổi hay mất giữa lượt)", "lock.held")


def check_snaps(log, want, meta_ncpu):
    """Ô `snap.*`; trả `{vòng: tải_ngoài (Fraction, lõi)}`."""
    path = log["path"]
    snaps = log["snaps"]
    loads = {}
    prev = None
    for r in range(want):
        start, done = snaps[2 * r], snaps[2 * r + 1]
        for s, kind in ((start, "start"), (done, "done")):
            if (s["round"], s["kind"]) != (r, kind):
                fail(path, s["line"], f"ảnh chụp vòng {s['round']} {s['kind']}, cần vòng {r} {kind}", "snap.order")
            if s["ncpu"] != meta_ncpu:
                fail(path, s["line"], f"ncpu={s['ncpu']} khác RTX_META ncpu={meta_ncpu}", "snap.ncpu")
        seq = ([prev] if prev else []) + [start, done]
        for a, b in zip(seq, seq[1:]):
            if b["wall_ns"] <= a["wall_ns"] or any(b[k] < a[k] for k in ("idle", "kernel", "user", "self",
                                                                          "children")):
                fail(path, b["line"], "wall không tăng hay bộ đếm giảm", "snap.order")
        if prev and start["wall_ns"] - prev["wall_ns"] > ROUND_GAP_NS:
            fail(path, start["line"], f"khoảng giữa vòng {r - 1} và {r} > 120 s", "snap.gap")
        dwall = done["wall_ns"] - start["wall_ns"]
        dtotal = (done["kernel"] + done["user"]) - (start["kernel"] + start["user"])
        dbusy = dtotal - (done["idle"] - start["idle"])
        dtree = (done["self"] - start["self"]) + (done["children"] - start["children"])
        ratio = Fraction(dtotal * 100, dwall * meta_ncpu)
        if abs(ratio - 1) > L.CPUS_TOLERANCE:
            fail(path, done["line"], f"vòng {r}: Σ thời gian CPU / (Δt · ncpu) = {float(ratio):.4f}, ngoài 1 ± 2 %",
                 "snap.cpus")
        if dtree > dbusy + TREE_SLACK:
            fail(path, done["line"], f"vòng {r}: Δcây {dtree} > Δbusy {dbusy} + 0,1 s", "snap.tree")
        runs = log["runs"][start["run_count"]:done["run_count"]]
        if done["children"] - start["children"] != sum(x["end"]["cpu"] for x in runs):
            fail(path, done["line"], f"vòng {r}: Δchildren khác Σ cpu của các lần chạy trong vòng", "snap.children")
        loads[r] = Fraction((dbusy - dtree) * 100, dwall)
        prev = done
    return loads


def run_lines_by_round(log, want):
    """[run.order] phần chung: mọi lần chạy nằm giữa start và done của đúng vòng của nó."""
    path = log["path"]
    by_round = {r: [] for r in range(want)}
    for idx, run in enumerate(log["runs"]):
        r = run["round"]
        if r not in by_round:
            fail(path, run["line"], f"vòng {r} ngoài {want} vòng", "run.order")
        start, done = log["snaps"][2 * r], log["snaps"][2 * r + 1]
        if not start["run_count"] <= idx < done["run_count"]:
            fail(path, run["line"], f"lần chạy của vòng {r} nằm ngoài ảnh chụp start/done của vòng đó", "run.order")
        by_round[r].append(run)
    return by_round


# --- Kiểm stdout của một lần chạy ------------------------------------------------------------------------------------


def parse_stdout(path, run):
    """Dòng máy đọc của stdout một lần chạy: `(config, title, pathm, pathg_gpu, busy, pathg_burst)`; [run.skipped],
    [run.done]."""
    kind = run["kind"]
    config, title, pathm, gpu, busy, bursts, done = None, None, [], [], [], [], None
    for n, text in run["lines"]:
        if text.startswith("SKIPPED"):
            fail(path, n, f"{text.strip()} (không adapter: không phải số đo)", "run.skipped")
        if done is not None and (text.startswith("PATHM") or text.startswith("PATHG")):
            fail(path, n, "dòng máy đọc sau dòng kết thúc", "run.done")
        if text in ("PATHM done", "PATHG done"):
            if text != ("PATHM done" if kind == "path" else "PATHG done"):
                fail(path, n, f"{text} trong lần chạy {kind}", "run.done")
            done = n
            continue
        if kind == "path" and title is None:
            m = PATH_TITLE.match(text)
            if m:
                title = (n, m.group(1))
                continue
        if kind == "busy":
            m = BUSY.match(text)
            if m:
                busy.append((n, m))
            continue
        if text.startswith("PATHM") or text.startswith("PATHG") or text.startswith("PROBE"):
            m = KV_LINE.match(text)
            if not m:
                fail(path, n, f"dòng máy đọc sai dạng: {text[:80]!r}", "log.schema")
            source, section = m.group(1), m.group(2)
            if source == "PATHM" and kind != "path":
                fail(path, n, "dòng PATHM trong lần chạy path-gpu", "run.done")
            f = fields(path, n, source, section, m.group(3))
            if (source, section) == ("PATHG", "config"):
                if config is not None:
                    fail(path, n, "PATHG config lặp lại", "run.done")
                if pathm or gpu or bursts:
                    fail(path, n, "PATHG config phải đứng trước mọi dòng số liệu", "run.done")
                config = (n, f)
            elif (source, section) == ("PATHG", "burst"):
                bursts.append((n, f))
            elif source == "PATHG":
                gpu.append((n, f))
            else:
                pathm.append((n, section, f))
    if kind == "busy":
        if len(busy) != 1 or len(run["lines"]) != 1:
            fail(path, run["line"], "lần chạy busy cần đúng một dòng BUSY", "gauge.busy")
        return None, None, [], [], busy, []
    if config is None:
        fail(path, run["line"], f"lần chạy {kind} không có dòng PATHG config", "run.done")
    if done is None:
        fail(path, run["line"], f"lần chạy {kind} không kết thúc bằng dòng done", "run.done")
    if kind == "path" and gpu:
        fail(path, gpu[0][0], "dòng PATHG gpu trong lần chạy path", "run.done")
    return config, title, pathm, gpu, busy, bursts


def check_config(path, run, config, title, bursts):
    """[config.mode], [adapter.header], [adapter.burst] của một lần chạy; trả tên adapter do bộ vẽ của lần chạy báo."""
    n, c = config
    if c["mode"] != run["kind"] or c["msaa"] != run["mode"]:
        fail(path, n, f"PATHG config mode={c['mode']} msaa={c['msaa']} khác lần chạy {run['kind']} {run['mode']}",
             "config.mode")
    if run["kind"] == "path":
        if title is None or title[1] != c["adapter"]:
            fail(path, title[0] if title else n, "dòng `## path ...` thiếu hay ghi adapter khác PATHG config",
                 "adapter.header")
    check_bursts(path, run, config, bursts)
    return c["adapter"]


def check_bursts(path, run, config, bursts):
    """[adapter.burst], [adapter.backend] của phần burst: bộ vẽ riêng của `headless::run`, không có tên qua API công
    khai. Dòng của nó chỉ được ghi `unverified`; một tên hay backend ở đó là tuyên bố không có bằng chứng."""
    if run["kind"] != "path":
        if bursts:
            fail(path, bursts[0][0], "dòng PATHG burst trong lần chạy path-gpu (không có phần burst)", "adapter.burst")
        return
    got = [f["scenario"] for _, f in bursts]
    if got != list(L.HEADLESS_BURSTS):
        fail(path, bursts[0][0] if bursts else config[0], f"PATHG burst của các kịch bản {got}, cần đúng "
                                                          f"{L.HEADLESS_BURSTS}", "adapter.burst")
    for n, f in bursts:
        if f["backend"] != UNVERIFIED:
            fail(path, n, f"PATHG burst {f['scenario']} ghi backend={f['backend']!r}, cần {UNVERIFIED}",
                 "adapter.backend")
        if f["adapter"] != UNVERIFIED:
            fail(path, n, f"PATHG burst {f['scenario']} ghi adapter={f['adapter']!r}: bộ vẽ của headless::run không "
                          f"cho tên adapter, phần burst không có bằng chứng định danh (cần {UNVERIFIED})",
                 "adapter.burst")


def check_adapter_identity(path, n, c, expect):
    """[adapter.software], [adapter.backend], [adapter.expect] của một dòng `PATHG config` (tên do bộ vẽ báo)."""
    if K.software_name(c["adapter"]) or c["software_flag"] != "0":
        fail(path, n, f"adapter phần mềm {c['adapter']!r} (software_flag={c['software_flag']}): không đo trên adapter "
                      f"phần mềm", "adapter.software")
    if c["backend"] != UNVERIFIED:
        fail(path, n, f"backend={c['backend']!r}: bộ vẽ không cho backend qua API công khai, cần {UNVERIFIED} (tuyên "
                      f"bố không kiểm được)", "adapter.backend")
    if expect.lower() not in c["adapter"].lower():
        fail(path, n, f"tên adapter {c['adapter']!r} do bộ vẽ báo không chứa {expect!r}", "adapter.expect")


def nearest_rank(values, p):
    """Phân vị hạng gần nhất như `Percentiles::of` của engine: phần tử thứ ⌈p·n/100⌉ (ít nhất 1) của dãy đã sắp."""
    s = sorted(values)
    return s[max(-(-p * len(s) // 100), 1) - 1]


def check_gpu(path, r, mode, gpu):
    """Ô `gpu.*` của một lần chạy path-gpu; trả `{cảnh: trường}`."""
    want = K.gpu_scene_order(r)
    got = [f["scene"] for _, f in gpu]
    if got != want:
        fail(path, gpu[0][0] if gpu else 0, f"vòng {r}: cảnh {got}, cần {want}", "gpu.order")
    out = {}
    for n, f in gpu:
        s = f["scene"]
        if f["round"] != r or f["msaa"] != mode:
            fail(path, n, f"PATHG gpu round={f['round']} msaa={f['msaa']}, cần {r} {mode}", "gpu.round")
        if (f["width"], f["height"], f["scale"]) != (*GPU_SIZE, GPU_SCALE):
            fail(path, n, f"{s}: {f['width']}×{f['height']} scale {float(f['scale']):g}, cần 1920×1080 scale 1,5",
                 "gpu.size")
        if (f["warmup"], f["frames"]) != (GPU_WARMUP, GPU_FRAMES) or f["samples"] > f["frames"] or \
                f["warmup_excluded"] > f["warmup"] or f["drained"] > GPU_DRAIN:
            fail(path, n, f"{s}: warmup={f['warmup']} frames={f['frames']} samples={f['samples']} warmup_excluded="
                          f"{f['warmup_excluded']} drained={f['drained']} ngoài miền", "gpu.frames")
        if len(f["gpu_ns"]) != f["samples"]:
            fail(path, n, f"{s}: gpu_ns có {len(f['gpu_ns'])} số, samples={f['samples']}", "gpu.list")
        ns = f["gpu_ns"]
        want_stats = (nearest_rank(ns, 50), min(ns), max(ns)) if ns else (None, None, None)
        if (f["gpu_p50_ns"], f["gpu_min_ns"], f["gpu_max_ns"]) != want_stats:
            fail(path, n, f"{s}: p50/min/max in ra khác tính lại từ gpu_ns {want_stats}", "gpu.stats")
        if f["paths"] != GPU_PATHS[s]:
            fail(path, n, f"{s}: paths={f['paths']}, cần {GPU_PATHS[s]}", "gpu.paths")
        if f["passes"] < 1:
            fail(path, n, f"{s}: passes=0", "gpu.passes")
        if f["skipped_frames"] > f["frames"] or f["degraded_frames"] > f["frames"]:
            fail(path, n, f"{s}: skipped/degraded > frames", "gpu.counts")
        out[s] = f
    return out


def gpu_valid(f):
    return (f["samples"] == f["frames"] and f["skipped_frames"] == 0 and f["degraded_frames"] == 0
            and f["samples_dropped"] == 0 and f["untimed_passes"] == 0 and f["paths_dropped"] == 0)


def check_pathm(path, r, rows):
    """Ô E của phần `PATHM` (như `validate_path` của kit Linux, bỏ phần probe). Trả dữ liệu đã chuẩn hoá."""
    hit = [(n, f) for n, s, f in rows if s == "hit"]
    miss = [(n, f) for n, s, f in rows if s == "miss"]
    reject = [(n, f) for n, s, f in rows if s == "reject"]
    bsum_rows = [(n, f) for n, s, f in rows if s == "bsum"]
    bframe_rows = [(n, f) for n, s, f in rows if s == "bframe"]

    def one_each(items, keyf, keys, label):
        table = {}
        for n, f in items:
            k = keyf(f)
            if k in table:
                fail(path, n, f"vòng {r}: {label} {k} lặp lại", "log.missing")
            table[k] = (n, f)
        for k in keys:
            if k not in table:
                fail(path, items[0][0] if items else 0, f"vòng {r}: thiếu {label} {k}", "log.missing")
        return table

    hit_t = one_each(hit, lambda f: f["scene"], L.HIT_ALL, "hit")
    miss_t = one_each(miss, lambda f: (f["case"], f["kind"]),
                      [(c, k) for c in L.MISS_CASES for k in ("miss", "hit")], "miss")
    reject_t = one_each(reject, lambda f: f["scenario"], [L.REJECT], "reject")
    want = [L.HIT_ALL[(k + r) % len(L.HIT_ALL)] for k in range(len(L.HIT_ALL))]
    if [f["scene"] for _, f in hit] != want:
        fail(path, hit[0][0], f"vòng {r}: thứ tự cảnh hit khác {want}", "fr.order")
    kinds = ["miss", "hit"] if r % 2 == 0 else ["hit", "miss"]
    if [(f["case"], f["kind"]) for _, f in miss] != [(c, k) for c in L.MISS_CASES for k in kinds]:
        fail(path, miss[0][0], f"vòng {r}: thứ tự khối miss/hit sai (đảo theo vòng)", "fr.order")
    for n, f in hit + miss + reject:
        if f["round"] != r:
            fail(path, n, f"vòng {r}: dòng ghi round={f['round']}", "fr.round")
        if f["frames"] != L.PATH_FRAMES:
            fail(path, n, f"vòng {r}: frames={f['frames']}, cần {L.PATH_FRAMES}", "fr.frames")
    for n, f in hit:
        s = f["scene"]
        if f["paths"] != L.HIT_PATHS[s]:
            fail(path, n, f"hit {s} paths={f['paths']}, cần {L.HIT_PATHS[s]}", "hit.paths")
        if f["verts"] != L.HIT_CLOSED[s]:
            fail(path, n, f"hit {s} verts={f['verts']}, cần {L.HIT_CLOSED[s]}", "hit.verts")
    for n, f in miss + reject:
        kind = "miss" if "case" in f else "reject"
        if not f["budget_errors"] <= f["errors"] <= f["frames"]:
            fail(path, n, f"{kind}: cần budget_errors ≤ errors ≤ frames", f"{kind}.errors")
        if kind == "miss":
            if f["lines"] != L.MISS_CASES[f["case"]]:
                fail(path, n, f"miss {f['case']} lines={f['lines']}", "miss.lines")
            if f["segments"] != f["lines"] + 1:
                fail(path, n, f"miss {f['case']} segments={f['segments']}, cần lines + 1", "miss.segments")
            if f["dropped"] > f["frames"]:
                fail(path, n, f"miss {f['case']} dropped > frames", "miss.dropped")
        else:
            if f["paths"] != L.BURSTS[L.REJECT]:
                fail(path, n, f"reject paths={f['paths']}, cần {L.BURSTS[L.REJECT]}", "reject.paths")
            if f["dropped"] > f["frames"] * f["paths"]:
                fail(path, n, "reject dropped > frames · paths", "reject.dropped")
    bsum = one_each(bsum_rows, lambda f: (f["scenario"], f["burst"]),
                    [(s, b) for s in L.HEADLESS_BURSTS for b in L.BURST_IDS], "bsum")
    for n, f in bsum_rows:
        if f["burst"] not in L.BURST_IDS:
            fail(path, n, f"bsum đợt {f['burst']} ngoài {L.BURST_IDS}", "bframe.burst")
        if f["paths"] != L.BURSTS[f["scenario"]]:
            fail(path, n, f"bsum {f['scenario']} paths={f['paths']}", "bsum.paths")
    groups = {}
    for n, f in bframe_rows:
        s = f["scenario"]
        if (s, f["burst"]) not in bsum:
            fail(path, n, f"bframe ({s}, đợt {f['burst']}) không có bsum", "bframe.burst")
        if f["scale"] != Fraction(str(L.BURST_SCALES[s])):
            fail(path, n, f"bframe {s} scale={float(f['scale']):g}, cần {L.BURST_SCALES[s]:g}", "bframe.scale")
        if f["deferred"] > L.BURSTS[s] or f["dropped"] > L.BURSTS[s]:
            fail(path, n, f"bframe {s}: deferred/dropped > {L.BURSTS[s]}", "bframe.counts")
        groups.setdefault((s, f["burst"]), []).append((n, f))
    bframes = {k: L._frames_of(path, groups.get(k, []), f"vòng {r}: bframe {k[0]} đợt {k[1]}", (f["frames"], n),
                               "bframe.frames")
               for k, (n, f) in bsum.items()}
    return {"hit": {k: f for k, (_, f) in hit_t.items()}, "miss": {k: f for k, (_, f) in miss_t.items()},
            "reject": reject_t[L.REJECT][1], "bsum": {k: f for k, (_, f) in bsum.items()}, "bframes": bframes}


# --- Một lượt đo -----------------------------------------------------------------------------------------------------


def load_measure(path):
    """Đọc và kiểm một lượt `measure`. Trả dict: meta, adapter (định danh), loads, data[(vòng, cấu hình)] =
    {"path": dữ liệu PATHM, "gpu": {cảnh: trường}}, stderr, nvsmi."""
    log = read_log(path)
    check_meta(log, "measure")
    m = log["meta"]
    a = log["adapter"]
    if a is None:
        fail(path, 2, "thiếu khối ADAPTER_CHECK", "run.adapter_check")
    configs = [(n, t) for n, t in a["lines"] if t.startswith("PATHG config ")]
    if a["exit"] != 0 or len(configs) != 1 or not a["lines"] or a["lines"][-1][1] != "PATHG done":
        fail(path, a["line"], "ADAPTER_CHECK cần exit=0, một PATHG config, kết thúc `PATHG done`", "run.adapter_check")
    n0, text0 = configs[0]
    c0 = fields(path, n0, "PATHG", "config", text0[len("PATHG config"):])
    if c0["mode"] != "path-gpu" or c0["msaa"] != "Off":
        fail(path, n0, "ADAPTER_CHECK phải là path-gpu --msaa off", "run.adapter_check")
    check_adapter_identity(path, n0, c0, m["expect_adapter"])
    ident = c0["adapter"]
    check_frame(log, K.ROUNDS)
    check_lock_checks(log, K.ROUNDS)
    loads = check_snaps(log, K.ROUNDS, m["ncpu"])
    by_round = run_lines_by_round(log, K.ROUNDS)
    data = {}
    for r in range(K.ROUNDS):
        runs = by_round[r]
        sched = K.schedule(r)
        got = [(x["mode"], x["kind"]) for x in runs]
        if got != sched or [x["run"] for x in runs] != list(range(len(sched))):
            fail(path, runs[0]["line"] if runs else 0, f"vòng {r}: lịch {got}, cần {sched}", "run.order")
        for x in runs:
            want_argv = (["path", "--rounds", "1", "--frames", str(K.FRAMES)] if x["kind"] == "path"
                         else ["path-gpu", "--rounds", "1"]) + ["--first-round", str(r), "--msaa",
                                                                K.MODE_FLAG[x["mode"]]]
            if not x["argv"].endswith(" " + " ".join(want_argv)):
                fail(path, x["line"], f"argv {x['argv']!r} không kết thúc bằng {' '.join(want_argv)!r}", "run.order")
            if x["end"]["exit"] != 0 or x["end"]["timeout"] != "0":
                fail(path, x["end_line"], f"exit={x['end']['exit']} timeout={x['end']['timeout']}", "run.exit")
            config, title, pathm, gpu, _, bursts = parse_stdout(path, x)
            name = check_config(path, x, config, title, bursts)
            if name != ident:
                fail(path, config[0], f"bộ vẽ của lần chạy này báo adapter {name!r}, bộ vẽ của ADAPTER_CHECK báo "
                                      f"{ident!r}", "adapter.stable")
            check_adapter_identity(path, config[0], config[1], m["expect_adapter"])
            cell = data.setdefault((r, x["mode"]), {})
            if x["kind"] == "path":
                cell["path"] = check_pathm(path, r, pathm)
            else:
                cell["gpu"] = check_gpu(path, r, x["mode"], gpu)
    return {"path": path, "log": log, "meta": m, "adapter": c0, "ident": ident, "loads": loads, "data": data}


def same(values):
    return all(v == values[0] for v in values)


def det_diffs(run):
    """Ô D theo cấu hình: list `(mã ô, cấu hình, chi tiết)`."""
    diffs = []
    data = run["data"]
    for mode in K.MODES:
        rs = range(K.ROUNDS)
        p = [data[(r, mode)]["path"] for r in rs]
        g = [data[(r, mode)]["gpu"] for r in rs]
        for s in L.HIT_SCENES:
            vals = [(d["hit"][s]["instance_bytes"] - d["hit"]["base"]["instance_bytes"], d["hit"][s]["paths"],
                     d["hit"][s]["verts"], d["hit"][s]["buffers"] - d["hit"]["base"]["buffers"]) for d in p]
            if not same(vals):
                diffs.append(("hit.det", mode, s))
        for c in L.MISS_CASES:
            if not same([miss_class(d, c) for d in p]):
                diffs.append(("miss.det", mode, c))
        if not same([tuple(d["reject"][k] for k in ("paths", "frames", "errors", "budget_errors", "dropped"))
                      for d in p]):
            diffs.append(("reject.det", mode, L.REJECT))
        for s in L.HEADLESS_BURSTS:
            if not same([(sum(f["deferred"] for f in d["bframes"][(s, 1)]),
                          sum(f["dropped"] for f in d["bframes"][(s, 1)])) for d in p]):
                diffs.append(("bframe.det", mode, s))
            if not same([(d["bsum"][(s, 1)]["frames"], d["bsum"][(s, 1)]["app_requested"]) for d in p]):
                diffs.append(("bsum.det", mode, s))
        for s in K.GPU_SCENES:
            if not same([tuple(d[s][k] for k in ("paths", "primitives", "batches", "passes", "instance_bytes"))
                         for d in g]):
                diffs.append(("gpu.det", mode, s))
    return diffs


def miss_class(d, c):
    """Phân loại một ca `miss` trong một vòng (như kit Linux): `reject`, `clean` hay `other`."""
    blocks = [d["miss"][(c, k)] for k in ("miss", "hit")]
    if all(b["errors"] == b["budget_errors"] == b["frames"] == b["dropped"] for b in blocks):
        return "reject"
    if all(b["errors"] == 0 and b["dropped"] == 0 and b["encode_p50_ns"] is not None for b in blocks):
        return "clean"
    return "other"


def clean_rounds(run):
    return [r for r in range(K.ROUNDS) if run["loads"][r] < L.LOAD_Q]


def gpu_rounds(run, mode, scene, delta):
    """Vòng dùng được của một khoá GPU: vòng sạch mà cảnh (và `blank` nếu `delta`) hợp lệ [gpu.valid]. Trả list
    `(vòng, trường của cảnh, trường của blank)`."""
    out = []
    for r in clean_rounds(run):
        g = run["data"][(r, mode)]["gpu"]
        f, b = g[scene], g["blank"]
        if gpu_valid(f) and (not delta or gpu_valid(b)):
            out.append((r, f, b))
    return out


def cpu_series(run, mode, key):
    """Số theo vòng của một khoá CPU qua các vòng sạch: Δ p50 `encode_ns` (hit) hay (miss − hit) / số đoạn (miss)."""
    out = []
    for r in clean_rounds(run):
        d = run["data"][(r, mode)]["path"]
        if key.startswith("hit:"):
            s = key[4:]
            f, b = d["hit"][s], d["hit"]["base"]
            if None in (f["encode_p50_ns"], b["encode_p50_ns"]) or f["dropped"] or b["dropped"]:
                continue
            out.append(Fraction(f["encode_p50_ns"] - b["encode_p50_ns"]))
        else:
            c = key[5:]
            if miss_class(d, c) != "clean":
                continue
            out.append(Fraction(d["miss"][(c, "miss")]["encode_p50_ns"] - d["miss"][(c, "hit")]["encode_p50_ns"],
                                L.MISS_CASES[c]))
    return out


CPU_KEYS = [f"hit:{s}" for s in ("H1", "H2", "H3")] + ["miss:stroke1k", "miss:stroke10k"]
# Khoá GPU của từng hàng: (cấu hình, cảnh, Δ so `blank` cùng vòng).
GPU_KEYS = {
    "gpu_chart_10k": [("Off", "H3", False), ("Off", "H3", True)],
    "gpu_chart_10k_msaa": [(m, "H3", d) for m in ("X4", "Auto") for d in (False, True)],
    "gpu_path_modes": [(m, s, d) for m in K.MODES
                       for s, d in (("blank", False), ("H1", False), ("H2", False), ("H1", True), ("H2", True))],
}


def fmt(value):
    return "-" if value is None else num(value, ".1f")


def data_fields(values, pooled=None):
    """Trường số liệu của một khoá: `used` (vòng dùng được / số vòng), `n`, p50/p95/p99 hạng gần nhất của mẫu gộp
    (`pooled`: mọi mẫu GPU từng khung của các vòng dùng được; không có ⇒ `-`), trung vị/nhỏ nhất/lớn nhất của số theo
    vòng `values`."""
    st = L.stats([Fraction(v) for v in values])
    n = len(values) if pooled is None else len(pooled)
    pct = [nearest_rank(pooled, p) if pooled else None for p in (50, 95, 99)]
    return [("used", f"{len(values)}/{K.ROUNDS}"), ("n", n), ("p50", fmt(pct[0])), ("p95", fmt(pct[1])),
            ("p99", fmt(pct[2])), ("round_median", fmt(st[0])), ("round_min", fmt(st[1])), ("round_max", fmt(st[2]))]


def chart_label(run, det):
    """Kết luận một lượt của `gpu_chart_10k`. Ô D ở khoá (`det`) ⇒ chưa đủ: số tất định lệch thì không kết luận."""
    mode, scene, delta = CHART_KEY
    p50 = [f["gpu_p50_ns"] for _, f, _ in gpu_rounds(run, mode, scene, delta)]
    if det or len(p50) < L.MIN_CLEAN_PATH:
        return INSUFFICIENT
    if statistics.median(p50) <= CHART_LIMIT_NS:
        return PASS
    return FAIL if min(p50) > CHART_LIMIT_NS else INSUFFICIENT


def analyse(run):
    """Số liệu một lượt. Bộ công cụ không tự đặt tiêu chí (mục 4 của Codex pathb9rtx-r1): chỉ khoá `Off:H3` của
    `gpu_chart_10k` có nhãn kết luận, theo tiêu chí đã đăng ký ở 7.1; mọi khoá và hàng khác mang `CHƯA_ĐĂNG_KÝ`.
    Mỗi khoá một dòng `RTX_DATA`; mỗi hàng một dòng `RTX_ROW` cho biết số liệu có đủ ≥ 3 vòng dùng được ở mọi khoá và
    không ô D không (`ĐỦ_3_VÒNG`/`THIẾU_VÒNG`, tình trạng số liệu chứ không phải kết luận).
    Trả `(dòng in, {hàng: tình trạng số liệu}, {hàng kết luận: nhãn}, dòng máy đọc, số ô D)`."""
    out, machine = [], []
    diffs = det_diffs(run)
    label = run["meta"]["run"]
    rows, labels = {}, {}

    def key(row, k, values, pooled, det, verdict=UNREGISTERED):
        f = data_fields(values, pooled) + [("det", int(det))]
        d = dict(f)
        out.append(f"| {row} | {k} | {d['used']} | {d['n']} | {d['p50']} | {d['p95']} | {d['p99']} | "
                   f"{d['round_median']} [{d['round_min']}..{d['round_max']}] | {'CÓ' if det else 'không'} | "
                   f"{verdict} |")
        machine.append(f"RTX_DATA run={label} row={row} key={k} label={verdict} " + " ".join(
            f"{a}={b}" for a, b in f))
        return len(values) >= L.MIN_CLEAN_PATH and not det

    out.append("Số liệu. Chỉ `gpu_chart_10k` (khoá Off:H3) có kết luận, theo 7.1; nhãn CHƯA_ĐĂNG_KÝ là số chưa có "
               "tiêu chí.")
    out.append("")
    out.append("| hàng | khoá | vòng dùng | n | p50 | p95 | p99 | theo vòng: trung vị [nhỏ nhất..lớn nhất] | lệch tất "
               "định | nhãn |")
    out.append("|---|---|---|---:|---:|---:|---:|---|---|---|")
    for row, keys in GPU_KEYS.items():
        enough = True
        for mode, scene, delta in keys:
            used = gpu_rounds(run, mode, scene, delta)
            bad = {s for code, m, s in diffs if code == "gpu.det" and m == mode}
            det = bool({scene, "blank"} & bad) if delta else scene in bad
            if delta:
                values = [f["gpu_p50_ns"] - b["gpu_p50_ns"] for _, f, b in used]
                ok = key(row, f"{mode}:{scene}-blank", values, None, det)
            else:
                values = [f["gpu_p50_ns"] for _, f, _ in used]
                verdict = UNREGISTERED
                if row in CONCLUDED_ROWS and (mode, scene, delta) == CHART_KEY:
                    verdict = labels[row] = chart_label(run, det)
                ok = key(row, f"{mode}:{scene}", values, [x for _, f, _ in used for x in f["gpu_ns"]], det, verdict)
            enough = enough and ok
        rows[row] = DATA_OK if enough else DATA_SHORT
    enough = True
    for mode in K.MODES:
        bad = {(code, s) for code, m, s in diffs if m == mode}
        for k in CPU_KEYS:
            det = (("hit.det", k[4:]) if k.startswith("hit:") else ("miss.det", k[5:])) in bad
            enough = key("cpu_path_modes", f"{mode}:{k}", cpu_series(run, mode, k), None, det) and enough
    rows["cpu_path_modes"] = DATA_OK if enough else DATA_SHORT
    for row in ROWS:
        machine.append(f"RTX_ROW run={label} row={row} label={labels.get(row, UNREGISTERED)} data={rows[row]}")
    ip11 = []
    for mode in K.MODES:
        for s in L.HEADLESS_BURSTS:
            vals = {(run["data"][(r, mode)]["path"]["bsum"][(s, 1)]["frames"],
                     run["data"][(r, mode)]["path"]["bsum"][(s, 1)]["app_requested"]) for r in range(K.ROUNDS)}
            ip11.append(f"{mode}/{s}: (khung, app tự xin) của đợt 1 {sorted(vals)}")
    out.append("")
    out.append("Đợt path (số tất định, chỉ số liệu; I-P11 kết luận ở home1): " + "; ".join(ip11))
    for code, mode, what in diffs:
        machine.append(f"PATH_DETERMINISTIC_DIFF run={label} mode={mode} item={what} [{code}]")
    return out, rows, labels, machine, len(diffs)


def toolchain(m):
    """SHA-256 của `rustc -Vv` + `cargo -V` của lượt (`provenance.toolchain_sha256`), hay None nếu thiếu."""
    return PV.toolchain_sha256(m["rustc"] or None, m["cargo"] or None)


def header(run):
    m, c = run["meta"], run["adapter"]
    lines = [f"# WP-PATH b9 trên GPU thật (issue #177), lượt {m['run']}: {run['path']}",
             f"- HEAD {m['head']}, tree {m['tree'] or '-'}, cây sạch {m['tree_clean']} ({TREE_CLEAN_SCOPE}), "
             f"kit {m['kit'][:12]}, "
             f"workload {m['workload'] or '-'}, tệp chạy {m['bin'] or '-'}, bắt đầu {m['started']}",
             f"- toolchain {toolchain(m) or '-'}: {(m['rustc'] or '-')!r}, {(m['cargo'] or '-')!r}",
             f"- máy {m['host']}, {m['os']}, CPU {m['cpu_name']} ({m['ncpu']} luồng), nguồn "
             f"{'cắm điện' if m['ac_power'] == '1' else 'không rõ'}, chế độ năng lượng {m['power_plan']}",
             f"- adapter {c['adapter']}: tên do chính các bộ vẽ đang đo báo (`adapter_name`), cùng một tên ở mọi bộ vẽ "
             f"có tên; backend không xác minh (`backend={UNVERIFIED}`), driver không ghi; phần burst không có bằng "
             f"chứng định danh (bộ vẽ của headless::run), không dùng cho kết luận về GPU",
             f"- khoá GPU: thẻ {m['lock_tag'] or '-'}, kết thúc {run['log']['end'][2]}"]
    if m["fake"] == "1":
        lines.insert(0, "DỮ LIỆU GIẢ (fake=1), KHÔNG PHẢI SỐ ĐO")
    lines.append("")
    lines.append("| vòng | tải_ngoài (lõi) | sạch |")
    lines.append("|---:|---:|---|")
    for r in range(K.ROUNDS):
        load = run["loads"][r]
        lines.append(f"| {r} | {num(load, '.3f')} | {'có' if load < L.LOAD_Q else 'KHÔNG'} |")
    temps = [f"{f['phase']}: {f['text']}" for _, f in run["log"]["nvsmi"] if f["ok"] == "1"]
    lines.append("")
    lines.append("nvidia-smi (" + NVSMI_COLUMNS + "): " + (" | ".join(temps) if temps else "không có"))
    errs = sum(len(x["stderr"]) for x in run["log"]["runs"])
    lines.append(f"stderr của frame_report: {errs} dòng" + (
        f" (đầu tiên: {next(t for x in run['log']['runs'] for t in x['stderr'])!r})" if errs else ""))
    lines.append("")
    return lines


NVSMI_COLUMNS = "tên, driver, pstate, nhiệt °C, xung SM, xung bộ nhớ, công suất W, tải GPU %, quạt %"


def emit(line):
    """In một dòng máy đọc; dữ liệu giả thì đổi thành `FAKE <dòng>` với `=` thành `: `."""
    if _RUN["fake"]:
        line = "FAKE " + line.replace("=", ": ")
    print(line)


# --- Cổng chấp nhận: bước 6 của kịch bản kiểm tay ---------------------------------------------------------------------


def load_tree_check(path):
    """Bằng chứng bước 6 (đầu ra của `test_proctree.manual_tree_check`, rồi của `sysquery.py tree`, nối vào một tệp): dict
    head, tree, host, os, python, started, ended (xong cả hai lệnh), sha256; không đạt ⇒ `DataError` [tree.gate].
    Dòng không phải `TREE_*`/`LEFTOVER*` (vd. `mã=0`) được bỏ qua. Giới hạn: tệp văn bản do người chạy giữ, parser không
    chứng minh được nó không bị viết tay."""
    try:
        data, raw = read_lines(path)
    except OSError as e:
        fail(path, 1, f"không đọc được bằng chứng bước 6: {e}", "tree.gate")
    rows = []
    for n, line in enumerate(raw, 1):
        text = text_of(path, n, line, True)
        if text.startswith(("TREE_", "LEFTOVER")):
            rows.append((n, text))
    want = ["TREE_META", *(f"TREE_CHECK {name} ok" for name in K.TREE_CHECK_NAMES), "TREE_CHECK_ALL ok", "LEFTOVER_ALL none"]
    for i, head in enumerate(want):
        n, text = rows[i] if i < len(rows) else (len(raw) + 1, "")
        if text != head and (head.startswith("TREE_CHECK ") or not text.startswith(head + " ")):
            fail(path, n, f"bước 6 chưa đạt: cần `{head}`, có {text[:200]!r}", "tree.gate")
    if len(rows) != len(want):
        fail(path, rows[len(want)][0], f"bước 6: dòng thừa {rows[len(want)][1][:200]!r} (mỗi lần chạy một tệp)", "tree.gate")
    (n0, first), (n1, last), (n2, leftover) = rows[0], rows[-2], rows[-1]
    try:
        meta = fields(path, n0, "TREE_META", "", first[len("TREE_META"):])
        end = fields(path, n1, "TREE_CHECK_ALL", "", last[len("TREE_CHECK_ALL ok"):])
        left = fields(path, n2, "LEFTOVER_ALL", "", leftover[len("LEFTOVER_ALL none"):])
    except DataError as e:
        raise DataError(f"{e} [tree.gate]") from None
    if {meta["platform"], end["platform"], left["platform"]} != {"win32"} \
            or (left["mark"], left["left"], left["unclear"]) != ("rtx-tree-", 0, 0):
        fail(path, n2, f"bước 6 phải chạy trên win32 và không còn sót tiến trình nào: {leftover[:200]!r}", "tree.gate")
    if meta["kit"] != K.kit_hash():
        fail(path, n0, f"bước 6 chạy với kit {meta['kit']}, kit này là {K.kit_hash()}: chạy lại bước 6", "tree.gate")
    times = [meta["started"], end["ended"], left["started"], left["ended"]]
    if not all(ended_before(a, b) for a, b in zip(times, times[1:])):
        fail(path, n2, f"bước 6: giờ bắt đầu kiểm, xong kiểm, bắt đầu và xong tìm tiến trình còn sót không theo thứ tự: {times}",
             "tree.gate")
    return {**meta, "ended": left["ended"], "sha256": hashlib.sha256(data).hexdigest()}


def tree_gate(logs):
    """[tree.gate] của các log sắp được báo số: trả SHA-256 của bằng chứng bước 6, hay None khi mọi log là dữ liệu giả."""
    real = [log for log in logs if log["meta"]["fake"] == "0"]
    if not real:
        return None
    if _RUN["tree_check"] is None:
        fail(real[0]["path"], 1, "log thật nhưng thiếu `--tree-check <đầu ra bước 6>`: chưa được dùng số nào của kit khi "
                                 "bước 6 (thu hồi cả cây trên Windows thật) chưa đạt", "tree.gate")
    tree = load_tree_check(_RUN["tree_check"])
    for log in real:
        for k in ("head", "tree", "host", "os", "python"):
            if tree[k] != log["meta"][k]:
                fail(log["path"], 1, f"{k}={log['meta'][k]!r}, bước 6 chạy với {tree[k]!r}: chạy lại bước 6", "tree.gate")
        if not ended_before(tree["ended"], log["meta"]["started"]):
            fail(log["path"], 1, f"bắt đầu {log['meta']['started']}, không sau khi bước 6 kết thúc {tree['ended']}: số đo "
                                 "trước khi bước 6 đạt không được dùng", "tree.gate")
    print(f"Bước 6 (thu hồi cả cây trên Windows): đạt, kết thúc {tree['ended']}, bằng chứng SHA-256 {tree['sha256']}")
    return tree["sha256"]


def run_report(path):
    run = load_measure(path)
    out, _, _, machine, diffs = analyse(run)
    tree_gate([run["log"]])
    for line in header(run) + out:
        print(line)
    for line in machine:
        emit(line)
    return 1 if diffs else 0


# --- Thước đo --------------------------------------------------------------------------------------------------------


def load_gauge(path):
    log = read_log(path)
    check_meta(log, "gauge")
    want = len(K.GAUGE_SPINNERS)
    check_frame(log, want)
    check_lock_checks(log, want)
    loads = check_snaps(log, want, log["meta"]["ncpu"])
    by_round = run_lines_by_round(log, want)
    for r, k in enumerate(K.GAUGE_SPINNERS):
        spin = log["spin"].get(r)
        if spin is None or spin[0] != k or spin[2] != 2 * r:
            fail(path, spin[1] if spin else log["eof"], f"vòng {r}: cần dòng spinners {k} ngay trước start",
                 "gauge.k")
        runs = by_round[r]
        if len(runs) != 1 or runs[0]["kind"] != "busy" or runs[0]["run"] != 0:
            fail(path, runs[0]["line"] if runs else log["eof"], f"vòng {r}: cần đúng một lần chạy busy", "gauge.busy")
        end = runs[0]["end"]
        if end["timeout"] != "0":
            fail(path, runs[0]["end_line"], f"vòng {r}: lần chạy busy quá hạn (timeout=1)", "gauge.timeout")
        if end["exit"] != 0:
            fail(path, runs[0]["end_line"], "lần chạy busy lỗi", "run.exit")
        busy = parse_stdout(path, runs[0])[4]
        n, m = busy[0]
        seconds = log["meta"]["seconds"]
        if Fraction(m.group(1)) != seconds:
            fail(path, n, f"vòng {r}: BUSY seconds={m.group(1)}, RTX_META seconds={float(seconds):g}", "gauge.seconds")
        s_ns, elapsed = seconds * 10**9, int(m.group(3))
        if not s_ns <= elapsed <= s_ns + BUSY_OVERRUN_NS:
            fail(path, n, f"vòng {r}: elapsed_ns={elapsed} ngoài [{s_ns}, {s_ns} + 0,5 s]", "gauge.elapsed")
        if not elapsed <= end["wall_ns"] <= s_ns + BUSY_WALL_SLACK_NS:
            fail(path, runs[0]["end_line"], f"vòng {r}: wall_ns={end['wall_ns']} ngoài [elapsed_ns {elapsed}, {s_ns} + "
                                            f"5 s]", "gauge.elapsed")
    extra = set(log["spin"]) - set(range(want))
    if extra:
        fail(path, log["eof"], f"dòng spinners của vòng {sorted(extra)} ngoài {want} vòng", "gauge.k")
    verdicts = []
    for r, k in enumerate(K.GAUGE_SPINNERS):
        lo, hi = L.GAUGE_BANDS_Q[k]
        x = loads[r]
        above = x >= hi if k in L.GAUGE_OPEN_UPPER else x > hi
        verdicts.append((r, k, x, (lo is None or x >= lo) and not above))
    return log, verdicts


def gauge_report(path):
    log, verdicts = load_gauge(path)
    tree_gate([log])
    if log["meta"]["fake"] == "1":
        print("DỮ LIỆU GIẢ (fake=1), KHÔNG PHẢI SỐ ĐO")
    print(f"# Thước đo tải nền (Windows, GetSystemTimes): {path}")
    print("| vòng | tiến trình bận | tải_ngoài (lõi) | dải | trong dải |")
    print("|---:|---:|---:|---|---|")
    for r, k, x, ok in verdicts:
        lo, hi = L.GAUGE_BANDS[k]
        band = (f"< {hi}" if lo is None else f"{lo}..{hi}")
        print(f"| {r} | {k} | {num(x, '.3f')} | {band} | {'có' if ok else 'KHÔNG'} |")
    passed = all(ok for *_, ok in verdicts)
    emit(f"GAUGE={'PASS' if passed else 'FAIL'}")
    return 0 if passed else 1


# --- Hai lượt --------------------------------------------------------------------------------------------------------

PAIR_KEYS = ["head", "tree", "kit", "linux_parse", "workload", "bin", "host", "os", "cpu_name", "ncpu", "rustc",
             "cargo", "expect_adapter", "wgpu_backend", "fake"]


def verdict_report(paths, gauge_path):
    a, b = paths
    if os.path.abspath(a) == os.path.abspath(b):
        fail(a, 1, "hai đầu vào là cùng một tệp", "run.distinct")
    # Theo NHÃN của lượt, không theo thứ tự đối số: mọi báo cáo dưới đây (`p1=`, `p2=`) lấy lượt theo vị trí.
    runs = sorted((load_measure(p) for p in paths), key=lambda r: r["meta"]["run"])
    a, b = (r["path"] for r in runs)
    labels = [r["meta"]["run"] for r in runs]
    if labels != K.RUNS:
        fail(b, 1, f"hai lượt phải là P1 và P2, có {labels}", "meta.pair")
    for k in PAIR_KEYS:
        if runs[0]["meta"][k] != runs[1]["meta"][k]:
            fail(b, 1, f"{k} khác giữa hai lượt", "meta.pair")
    if runs[0]["ident"] != runs[1]["ident"]:
        fail(b, 1, f"tên adapter khác giữa hai lượt: {runs[0]['ident']!r} và {runs[1]['ident']!r}", "adapter.pair")
    s0, s1 = runs[0]["log"]["snaps"][0], runs[1]["log"]["snaps"][0]
    if (runs[0]["log"]["data"] == runs[1]["log"]["data"] or runs[0]["meta"]["started"] == runs[1]["meta"]["started"]
            or tuple(s0[k] for k in SNAP_FIELDS[:4]) == tuple(s1[k] for k in SNAP_FIELDS[:4])):
        fail(b, 1, "hai lượt là một (cùng nội dung, giờ bắt đầu hay ảnh chụp đầu)", "run.distinct")
    (sa, ea), (sb, eb) = ((r["meta"]["started"], r["log"]["end"][2]) for r in runs)
    if may_overlap((sa, ea), (sb, eb)):
        fail(b, 1, f"hai lượt chạy chồng thời gian ([{sa}, {ea}] và [{sb}, {eb}]): hai driver chạy cùng lúc",
             "run.overlap")
    glog, gverdicts = load_gauge(gauge_path)
    for k in ("host", "cpu_name", "ncpu", "kit"):
        if glog["meta"][k] != runs[0]["meta"][k]:
            fail(gauge_path, 1, f"{k} của thước đo khác hai lượt", "gauge.pair")
    for run in runs:
        if not ended_before(glog["end"][2], run["meta"]["started"]):
            started = run["meta"]["started"]
            fail(gauge_path, glog["end"][0], f"thước đo kết thúc {glog['end'][2]}, không trước lúc {run['meta']['run']} "
                                             f"bắt đầu {started}: thước đo phải xong trước cả hai lượt đo", "gauge.order")
    if not all(ok for *_, ok in gverdicts):
        fail(gauge_path, 1, "thước đo không đạt: không báo số liệu hai lượt (chạy lại khi máy yên)", "gauge.pass")
    tree_sha = tree_gate([glog, *(r["log"] for r in runs)])
    results, code = [], 0
    for run in runs:
        out, rows, labels, machine, diffs = analyse(run)
        for line in header(run) + out:
            print(line)
        for line in machine:
            emit(line)
        print("")
        results.append((rows, labels))
        code = max(code, 1 if diffs else 0)
    verdicts = {}
    for row in ROWS:
        if row in CONCLUDED_ROWS:
            # Hai lượt cùng ĐẠT ⇒ ĐẠT, cùng KHÔNG ĐẠT ⇒ KHÔNG ĐẠT, còn lại CHƯA ĐỦ DỮ LIỆU (7.1).
            p1, p2 = (labels[row] for _, labels in results)
            verdicts[row] = p1 if p1 == p2 else INSUFFICIENT
        else:
            p1, p2 = (rows[row] for rows, _ in results)
        emit(f"RTX_VERDICT row={row} label={verdicts.get(row, UNREGISTERED)} p1={p1} p2={p2}")
    data_only = [row for row in ROWS if row not in CONCLUDED_ROWS]
    # Định danh GPU của cặp lượt: chỉ TÊN do bộ vẽ báo; backend không xác minh; phần burst không có định danh.
    # Bằng chứng binary đo là của HEAD sạch (cùng ở hai lượt, [meta.pair]): HEAD, tree, workload, tệp chạy, toolchain.
    m = runs[0]["meta"]
    emit(f"VERDICT={verdicts['gpu_chart_10k']} concluded={','.join(CONCLUDED_ROWS)} data_only={','.join(data_only)} "
         f"adapter={K.enc(runs[0]['ident'])} identity=renderer_name backend={UNVERIFIED} "
         f"wgpu_backend={K.enc(m['wgpu_backend'])} burst_identity=none "
         f"head={m['head'] or '-'} tree={m['tree'] or '-'} workload={m['workload'] or '-'} bin={m['bin'] or '-'} "
         f"toolchain={toolchain(m) or '-'} tree_check={tree_sha or '-'}")
    return code


# --- Kiểm dạng một lần chạy ------------------------------------------------------------------------------------------


def lint_report(path, kind, mode, r):
    _, lines = read_lines(path)
    run = {"line": 1, "kind": kind, "mode": mode, "round": r,
           "lines": [(i + 1, text_of(path, i + 1, x, True)) for i, x in enumerate(lines)]}
    config, title, pathm, gpu, _, bursts = parse_stdout(path, run)
    check_config(path, run, config, title, bursts)
    if kind == "path":
        check_pathm(path, r, pathm)
    else:
        check_gpu(path, r, mode, gpu)
    c = config[1]
    software = int(K.software_name(c["adapter"]) or c["software_flag"] == "1")
    print(f"LINT_OK kind={kind} msaa={mode} round={r} adapter={K.enc(c['adapter'])} software={software} "
          f"backend={K.enc(c['backend'])} pathm={len(pathm)} gpu={len(gpu)}")
    return 0


def main(argv):
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8")
    usage = __doc__.split("\n\n")[1]
    args = list(argv[1:])
    _RUN["fake"] = False
    _RUN["allow_fake"] = "--allow-fake" in args
    args = [x for x in args if x != "--allow-fake"]
    _RUN["tree_check"] = None
    if "--tree-check" in args[:-1]:
        i = args.index("--tree-check")
        _RUN["tree_check"] = args[i + 1]
        del args[i:i + 2]
    code = 2
    try:
        if LINUX_ERROR:
            raise DataError(f"{LINUX_PARSE_PATH}:1: {LINUX_ERROR}")
        if args[:1] == ["--gauge"] and len(args) == 2:
            code = gauge_report(args[1])
        elif args[:1] == ["--run"] and len(args) == 2:
            code = run_report(args[1])
        elif args[:1] == ["--verdict"] and len(args) == 5 and args[3] == "--gauge":
            code = verdict_report(args[1:3], args[4])
        elif args[:1] == ["--lint"] and len(args) == 8 and args[2::2] == ["--kind", "--msaa", "--round"] \
                and args[3] in K.KINDS and args[5] in K.MODES and args[7].isdigit():
            code = lint_report(args[1], args[3], args[5], int(args[7]))
        else:
            print(usage, file=sys.stderr)
            return 2
    except DataError as e:
        print(f"PARSE_ERROR {e}", file=sys.stderr)
        print(f"PARSE_ERROR {e}")
        return 2
    except Exception as e:  # noqa: BLE001 - lỗi ngoài dự kiến không được thành mã 0/1
        import traceback
        traceback.print_exc()
        print(f"PARSE_ERROR lỗi nội bộ khi đọc log: {type(e).__name__}: {e}")
        return 2
    if _RUN["fake"]:
        print("EVIDENCE: fake")
        return code + FAKE_EXIT
    return code


if __name__ == "__main__":
    sys.exit(main(sys.argv))
