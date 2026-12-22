"""Tách số của `changes/WP-PATH-perf/run.sh` (WP-PATH b9) và kết luận theo quy tắc đăng ký trước khi đo
(`changes/WP-PATH.md` mục 7.1, "Đăng ký b9"). Phần ABBA và kiểm thước đo kế thừa từ `changes/WP-MSAA-perf/parse.py`
(quy tắc WP-MSAA 7.3: cùng hằng `NOISE`, `LOAD`, `BUDGET`, `MIN_CLEAN`, cùng cách tính `tải_ngoài`, chênh, IQR, kết luận
hai lượt). Quy tắc 7.3 không đổi; các chỗ khác bản đó đều là sửa theo review, chỉ siết việc nhận log hay cách tính:
- b9 fix1: cận trên của dải k = 0 ở `--gauge` là MỞ (`tải_ngoài` < 0,25 như đăng ký; bản chép đọc 0,25 là đạt), xem
  `GAUGE_OPEN_UPPER`;
- b9 fix2: mọi chế độ đòi dòng `OTHERS_START=0` và `OTHERS_END=0` (7.1 "Máy", `machine_check`), xem dưới;
- b9 fix3: số học hữu tỉ chính xác (`Fraction`), ảnh chụp phải như máy thật (`check_snapshots`), hai lượt của một kết luận
  phải là hai lượt đo khác nhau (`distinct_runs`), dòng máy đọc nằm sau bảng;
- b9 fix5, fix6, fix7, fix8: metadata `KIT_META`, kit của log = kit của parser, log lịch sử, băm đầu vào, xem dưới;
- b9 fix9 (#176): mỗi lần chạy ABBA phải đủ ba phần overhead, viewports, viewports GpuTimings theo đúng thứ tự
  [abba.sections], các vòng không lồng nhau [snap.order]; ở `path`, phần probe chỉ sau `PATHM done` [part.order] và số
  lần lặp phải là chỗ probe dừng được [tess.target], [acount.target]; mỗi log chỉ đọc một lần (`read_log`).
Thêm `--verdict-one` (lượt `Auto` duy nhất) và phần `--path`, `--path-verdict` (chế độ `path` của `frame_report` cộng
probe nội bộ của kit), ở cuối tệp.

Dùng:
  python3 changes/WP-PATH-perf/parse.py <bench.log> --rounds N [--rows]          báo cáo một lượt ABBA (`Off` hay `Auto`)
  python3 changes/WP-PATH-perf/parse.py --verdict <lượt1.log> <lượt2.log> --rounds N   kết luận 7.3 của hai lượt `Off`
  python3 changes/WP-PATH-perf/parse.py --verdict-one <lượt.log> --rounds N      kết luận một lượt (`Auto`, I-P1)
  python3 changes/WP-PATH-perf/parse.py --gauge <gauge.log> --rounds N           kiểm thước đo `tải_ngoài`
  python3 changes/WP-PATH-perf/parse.py --path <path.log> --rounds N               báo cáo một lượt `path`
  python3 changes/WP-PATH-perf/parse.py --path-verdict <p1.log> <p2.log> --rounds 5
                                                                                 kết luận hai lượt `path` (5 vòng, 7.1)
  Thêm `--legacy-log NHÃN` vào mọi dạng trên: đọc log LỊCH SỬ (đo trước b9 fix5, không có dòng `KIT_META`); kết quả ghi
  rõ là lịch sử, KHÔNG dùng làm bằng chứng nghiệm thu (mã thoát 3/4, không 0). `--fix1-log` (log `path` của kit b9
  fix1) chỉ đi cùng `--legacy-log`. Thêm `--allow-kit-mismatch`: đọc log của kit khác để đối chiếu (mã 5/6, không 0).

Metadata của lượt đo (b9 fix5, mục chặn 2 của Codex): run.sh ghi ở đầu log bench đúng một dòng máy đọc
`KIT_META meta=2 mode=<abba|gauge|path> config=<Off|Auto|path> a=<SHA A> b=<SHA B hay -> tools=<SHA công cụ>
kit=<băm kit> fr=<SHA-256 của frame_report.rs> inputs=<băm đầu vào> rounds=<N>`. Mọi chế độ đòi dòng này (thiếu ⇒
PARSE_ERROR, không kết luận) và kiểm: mode đúng chế độ, cấu hình đúng kết luận (`--verdict`: `Off`; `--verdict-one`: `Auto`; `--gauge`: `Off`;
`path`: `path`), cặp SHA, `rounds` = `--rounds`; hai lượt của một kết luận phải cùng mọi trường (cùng cấu hình, cùng cặp
SHA, cùng kit, cùng frame_report.rs, cùng `inputs`). Tiêu đề báo cáo lấy cấu hình và SHA từ metadata. Bảng luật: `META_RULES`.
b9 fix6 (mục 5 của QC pathb9-fix5): `kit` phải bằng băm kit của CHÍNH parser này (`own_kit_hash`, các tệp cạnh
parse.py), để kết luận do đúng parser của kit đã đo; khác ⇒ [meta.kit]: đọc bằng parse.py của cây đo hay của worktree ở
SHA `tools`. `--allow-kit-mismatch` chỉ đọc để đối chiếu (cảnh báo ra stderr, tiêu đề ghi "KHÁC kit của parser này",
cuối đầu ra có `EVIDENCE=kit-mismatch`); b9 fix7 (mục 1 của QC pathb9-fix6 r2): như `--legacy-log`, mỗi dòng máy đọc
thành `KIT-MISMATCH <dòng>` với mọi `=` đổi thành `: ` (không token `VERDICT=` nào) và mã thoát 5 (mã gốc 0) hay 6 (mã
gốc 1), không bao giờ 0; lỗi dữ liệu vẫn là 2. `fr` (b9 fix6) là SHA-256 của
`crates/macon-engine/examples/frame_report.rs` của gốc cây đo (mã đo của chế độ `path`; ở abba là tệp của A, đã có
`cmp` của run.sh); parser chỉ kiểm miền và so giữa hai lượt, không so với tệp nào cạnh nó (cây đo không phải repo).

Dòng 7.1 "Máy" (b9 fix2): log phải có đúng một `OTHERS_START=<n>` trước ảnh chụp vòng đầu và đúng một `OTHERS_END=<n>`
sau ảnh chụp vòng cuối, cả hai bằng 0; khác ⇒ PARSE_ERROR (lượt không dùng). run.sh từ b9 fix2 ghi hai dòng này vào log
bench; log bench tách từ lượt cũ không có chúng, nên đọc lượt cũ bằng đầu ra ĐẦY ĐỦ của run.sh (nơi hai dòng đã in ra
stdout). `--fix1-log`: đọc log `path` của kit b9 fix1 (`ip9sum` chưa có `cap1`, `cap2`; xem đầu phần "Chế độ `path`").

Phần tách log (lịch ABBA, sáu lần chạy mỗi vòng, số đo, dòng "khung cuối", kiểm dữ liệu) chép từ
`changes/WP-RT1-perf/parse.py`. Hằng `NOISE = 0.03`, `LOAD = 1.0` giữ nguyên (`changes/WP-RT1-perf/parse.py:44-45`).
Chỉ đổi ĐẠI LƯỢNG so với `LOAD` (WP-MSAA 7.3, Q-M10):

    tải_ngoài(vòng) = (Δbusy của /proc/stat − ΔCPU của cây tiến trình bench) / Δt      [đơn vị: lõi]

- `busy` = tổng tám cột đầu của dòng `cpu` (user nice system idle iowait irq softirq steal) trừ idle và iowait, chia
  `CLK_TCK`. guest, guest_nice đã nằm trong user, nice nên không cộng.
- CPU của cây bench = utime + stime của chính shell `run.sh` cộng cutime + cstime (tiến trình con đã chờ xong, gồm
  `timeout`, bench và mọi luồng llvmpipe), cột 14 đến 17 của `/proc/<pid>/stat`, chia `CLK_TCK`.
- Δt = hiệu cột đầu của `/proc/uptime`.
- Mỗi vòng có hai ảnh chụp, dòng `== round <i> start, ...` và `== round <i> done, ...`, run.sh ghi bằng builtin của
  bash (không fork), ngoài mọi lần chạy bench của vòng.

loadavg 1 phút thô (lớn nhất của hai dòng start/done, như RT1) VẪN được đọc, in trong báo cáo, nhưng KHÔNG dùng để loại
vòng.

Vòng sạch cho một số đo và một phép so (X, Y): hai lần X chênh nhau ≤ 3 %, hai lần Y chênh nhau ≤ 3 % (`noisy`, như RT1)
VÀ `tải_ngoài < 1,0`. Chênh của vòng = mean(X₁, X₂) / mean(Y₁, Y₂) − 1, (X, Y) = (A, B) hay (A, A2).

Quy tắc kết luận (7.3), chỉ cho bảy số đo bị ràng buộc `BOUND` (p50 `render` của `overhead` ở bốn mức, p50 `render`
của `viewports` ở M = 0, 4, 15). Một lượt **đủ phân giải** cho một số đo khi có ≥ 8 vòng sạch ở A/B và ≥ 8 vòng sạch
ở A/A', và IQR của A/A' trên vòng sạch nằm trọn trong ±2 %. Hai lượt, xét từ trên xuống:

- KHÔNG ĐẠT: cả hai lượt đủ phân giải và cả hai trung vị A/B > +2 %; HOẶC cả hai lượt có ≥ 8 vòng sạch (ở A/B và ở
  A/A') và ở mỗi lượt trung vị A/B > +2 % và > chênh lớn nhất của A/A' trong lượt đó. "Chênh lớn nhất" đọc là độ lớn
  lớn nhất |chênh| trên các vòng sạch A/A' (bề rộng sàn nhiễu về cả hai phía; diễn giải đăng ký ở 7.3);
- ĐẠT: cả hai lượt đủ phân giải và cả hai trung vị A/B ≤ +2 %;
- CHƯA ĐỦ DỮ LIỆU: mọi trường hợp còn lại.

Kết luận chung = mức xấu nhất trong bảy số đo (KHÔNG ĐẠT, rồi CHƯA ĐỦ DỮ LIỆU, rồi ĐẠT).

Kiểm thước đo (`--gauge`): log của `MODE=gauge bash run.sh`, mỗi vòng có thêm dòng `== round <i> spinners <k>` (k tiến
trình bận một lõi chạy suốt vòng, ghim lõi ngoài lõi của bench). Đạt khi MỌI vòng nằm trong dải đăng ký `GAUGE_BANDS`:
k = 0 ⇒ `tải_ngoài` < 0,25 (gần 0; 0,25 là không đạt, sửa b9 fix1); k = 1 ⇒ 0,75..1,25 (khoảng 1,0, gồm hai đầu);
k = 2 ⇒ 1,75..2,25 (khoảng 2,0, gồm hai đầu, nên ≥ `LOAD`:
vòng bị loại); và có ít nhất một vòng cho mỗi k.

Lỗi dữ liệu (thiếu, thừa, sai dạng) ⇒ `PARSE_ERROR <tệp>:<dòng>: <lý do>` ra stderr và stdout, mã thoát 2, không in
bảng. Dòng "khung cuối" khác nhau giữa các lần chạy cùng mã (A với A2, B với B) ⇒ `FRAME_COUNTERS_SAME=0`, mã 1. Kết luận
7.3 không đổi mã thoát (in ở dòng `VERDICT=`); `--gauge` trả 1 khi thước đo không đạt.

Mọi ngoại lệ khác khi đọc log (lỗi nội bộ của parser) cũng in `PARSE_ERROR` và trả mã 2, không bao giờ 0 hay 1.

Phần `--path`, `--path-verdict` (b9 fix1, bảng ràng buộc chéo b9 fix2): bảng đầy đủ (khoá bắt buộc, số mẫu hợp lệ tối
thiểu, trường, miền và ràng buộc chéo của từng trường, điều kiện kết luận) ở đầu phần "Chế độ `path`" dưới. Mã: 2 log
sai (ô E), 1 số tất định lệch giữa các vòng (ô D, hàng liên quan CHƯA ĐỦ DỮ LIỆU), 0 còn lại.

`--verdict-one` (lượt `Auto`, chỉ một lượt nên quy tắc hai lượt không áp được; đăng ký b9): áp điều kiện của 7.3 cho một
lượt, xét từ trên xuống: KHÔNG ĐẠT nếu đủ phân giải và trung vị A/B > +2 %, hoặc ≥ 8 vòng sạch (A/B và A/A') và trung vị
A/B > +2 % và > |chênh| lớn nhất của A/A'; ĐẠT nếu đủ phân giải và trung vị A/B ≤ +2 %; còn lại CHƯA ĐỦ DỮ LIỆU.

`--legacy-log NHÃN` (b9 fix5, đổi ở b9 fix6): log lịch sử không có `KIT_META` nên không kiểm được nó là cấu hình nào,
của cặp SHA nào, kit nào. Chỉ đọc qua cờ này; log có `KIT_META` mà kèm cờ ⇒ từ chối. Đầu ra mở bằng dòng "LỊCH SỬ,
KHÔNG CÓ METADATA" và dòng `EVIDENCE=legacy`. Mỗi dòng máy đọc thành `LEGACY <dòng>` với mọi `=` đổi thành `: ` (vd.
`LEGACY VERDICT: ĐẠT`), nên đầu ra lịch sử không chứa token `VERDICT=` nào, kể cả với bộ đọc không neo đầu dòng (fix5
dùng tiền tố `LEGACY_`, còn chứa `VERDICT=`: mục 4 của QC pathb9-fix5). Mã thoát riêng: 3 (đọc xong, mã gốc 0) hay 4
(đọc xong, mã gốc 1), không bao giờ 0; lỗi dữ liệu vẫn là 2. Kiểm số liệu như log thường.
"""

import hashlib
import io
import os
import re
import statistics
import sys
from collections import namedtuple
from decimal import ROUND_HALF_UP, Decimal, localcontext
from fractions import Fraction

LEVELS = ["Off", "Counters", "Timings", "GpuTimings"]
VIEWPORTS = [0, 4, 15]
KEYS = ([f"render:{lv}" for lv in LEVELS] + ["encode:Timings", "encode:GpuTimings"]
        + [f"vp:render:M{m}" for m in VIEWPORTS] + [f"vp:render95:M{m}" for m in VIEWPORTS]
        + [f"vp:encode:M{m}" for m in VIEWPORTS])
# Bảy số đo bị ràng buộc của 7.3; p95 và `encode` chỉ báo số.
BOUND = [f"render:{lv}" for lv in LEVELS] + [f"vp:render:M{m}" for m in VIEWPORTS]
FRAMES = LEVELS + [f"M{m}" for m in VIEWPORTS]
NOISE = 0.03
LOAD = 1.0
BUDGET = 2.0
MIN_CLEAN = 8
RUNS = 2
LABELS = ["A", "B", "A2"]
FAIL, INSUFFICIENT, PASS = "KHÔNG ĐẠT", "CHƯA ĐỦ DỮ LIỆU", "ĐẠT"
# Thứ tự từ xấu nhất: kết luận chung là phần tử đầu tiên có mặt.
SEVERITY = [FAIL, INSUFFICIENT, PASS]
# Dải đăng ký của phép kiểm thước đo: số tiến trình bận ⇒ (dưới, trên), `None` là không chặn.
GAUGE_BANDS = {0: (None, 0.25), 1: (0.75, 1.25), 2: (1.75, 2.25)}
# k có cận trên MỞ (đăng ký: k = 0 ⇒ `tải_ngoài` < 0,25); các cận còn lại đóng (0,75..1,25 và 1,75..2,25 gồm hai đầu).
GAUGE_OPEN_UPPER = {0}


# --- Số học chính xác (b9 fix3, mục 2 của Codex pathb9-r3) ---------------------------------------------------------
# Mọi số đọc từ log là số thập phân viết ra, nên đọc thẳng thành `Fraction` (không qua float) và MỌI phép tính dẫn tới
# một so sánh với ngưỡng (chênh, nhiễu, tải_ngoài, IQR, dải thước đo, ns/đỉnh, ns/đoạn, ns/u, ns/bước) là số hữu tỉ
# chính xác. Bản float cho 30,6 / 30 − 1 = 2,0000000000000018 % > 2 %. Số in ra làm tròn từ giá trị đúng (`num`).


def Q(x):
    """Giá trị hữu tỉ chính xác của một hằng thập phân (vd. `Q(0.03)` = 3/100, không phải float gần 0,03)."""
    return Fraction(str(x))


NOISE_Q, LOAD_Q, BUDGET_Q = Q(NOISE), Q(LOAD), Q(BUDGET)
GAUGE_BANDS_Q = {k: (None if lo is None else Q(lo), Q(hi)) for k, (lo, hi) in GAUGE_BANDS.items()}
QUARTER, THREE_QUARTERS = Fraction(1, 4), Fraction(3, 4)
# Mọi biểu thức của parser dùng `[0-9]` (chữ số ASCII), không `\d` (b9 fix6, mục 9 của QC pathb9-fix5: `\d` của Python
# khớp mọi chữ số Unicode, vd. `rounds=1٠` từng được nhận như 10).
DECIMAL_TEXT = re.compile(r"[0-9]+(?:\.[0-9]+)?")


def decimal_value(text):
    """Số thập phân không âm viết trong log (chữ số, tuỳ chọn một dấu chấm) ⇒ `Fraction` đúng. Dạng khác (dấu, mũ,
    `nan`, `inf`, `_`, rỗng) ⇒ `ValueError`."""
    if not DECIMAL_TEXT.fullmatch(text):
        raise ValueError("cần số thập phân không âm (chữ số, tuỳ chọn một dấu chấm)")
    return Fraction(text)


def num(value, spec):
    """In `value` (Fraction hay int) theo `spec` kiểu `format` ('+.2f', '.3f', ...), làm tròn nửa ra xa 0 từ giá trị
    ĐÚNG (Decimal 60 chữ số), không qua float."""
    value = Fraction(value)
    with localcontext() as ctx:
        ctx.prec = 60
        ctx.rounding = ROUND_HALF_UP
        d = Decimal(value.numerator) / Decimal(value.denominator)
        return format(d, spec)


def schedule(i):
    """Thứ tự sáu lần chạy của vòng `i` (lịch ABBA), như hàm `order` của run.sh: vòng chẵn A B B A, vòng lẻ B A A B,
    hai lần A2 đối xứng ở vị trí xoay theo `(i // 2) % 3`."""
    seq = [["A2", "X", "Y", "Y", "X", "A2"], ["X", "A2", "Y", "Y", "A2", "X"], ["X", "Y", "A2", "A2", "Y", "X"]]
    x, y = ("A", "B") if i % 2 == 0 else ("B", "A")
    return [{"X": x, "Y": y}.get(w, w) for w in seq[(i // 2) % 3]]


class DataError(Exception):
    """Log thiếu, thừa hay sai dạng; thông báo bắt đầu bằng `<tệp>:<dòng>:`."""


# Ảnh chụp đầu/cuối vòng: loadavg 1 phút, uptime (s), tám cột `cpu` (tick), bốn cột thời gian của cây bench (tick).
Snap = namedtuple("Snap", "loadavg uptime cpu tree line")

HEAD = re.compile(r"^=== round ([0-9]+) run (A2|A|B) ([12]) order (\S+)")
SNAP_LINE = re.compile(r"^== round ([0-9]+) (start|done), loadavg (\S+)[^,]*, uptime (\S+)[^,]*, cpu ((?:[0-9]+ ){7}[0-9]+), "
                       r"tree ([0-9]+) ([0-9]+) ([0-9]+) ([0-9]+)\s*$")
# Dòng `== round <i> start|done` không khớp `SNAP_LINE` là sai dạng (vd. thiếu cột của cây bench).
SNAP_PREFIX = re.compile(r"^== round ([0-9]+) (start|done)\b")
SPIN_LINE = re.compile(r"^== round ([0-9]+) spinners ([0-9]+)\s*$")
CLK_LINE = re.compile(r"^CLK_TCK ([0-9]+)\s*$")
LAST = re.compile(r"^### FrameReport mức (\w+) \(khung cuối: (.*)\)")
VP_LAST = re.compile(r"^### viewports M=([0-9]+) \(khung cuối: (.*)\)")


def read_log(path):
    """Byte của log. Trong một lần gọi `main`, mỗi đường dẫn chỉ được đọc MỘT lần (b9 fix9, #176): mọi bước kiểm, định
    danh và báo cáo dùng cùng một bản, kể cả khi tệp đổi giữa chừng. Ngoài `main` (test gọi thẳng hàm): không giữ lại."""
    logs = _RUN["logs"]
    if logs is None or path not in logs:
        with open(path, "rb") as f:
            data = f.read()
        if logs is None:
            return data
        logs[path] = data
    return logs[path]


def read_text(path):
    """Log dưới dạng tệp văn bản (UTF-8, byte sai thành U+FFFD) trên các byte của `read_log`."""
    return io.TextIOWrapper(io.BytesIO(read_log(path)), encoding="utf-8", errors="replace")


def parse(path):
    """Đọc log, kiểm từng dòng. Trả `(runs, frames, orders, snaps, where, clk, spinners)`:
    `runs[(vòng, nhãn, lần)] = {khoá: ms}`, `frames[(vòng, nhãn, lần)] = {mục: dòng khung cuối}`,
    `orders[vòng] = (thứ tự, dòng)`, `snaps[vòng] = {"start"|"done": Snap}`, `where[(vòng, nhãn, lần)] =
    {"head": dòng, khoá/mục: dòng}`, `clk = (CLK_TCK, dòng)` hay `None`, `spinners[vòng] = (k, dòng)`."""
    runs, frames, orders, snaps, where, spinners = {}, {}, {}, {}, {}, {}
    clk = None
    cur = None
    part = None
    section = None
    gpu_rows = []

    def fail(n, reason):
        raise DataError(f"{path}:{n}: {reason}")

    def close_run(n):
        """Hết lần chạy đang đọc (dòng cấu trúc kế tiếp hay hết log): phải đã qua đủ ba phần, phần cuối đủ hàng."""
        if cur is not None and (part != "vpgpu" or gpu_rows != [f"M={m}" for m in VIEWPORTS]):
            fail(n, f"vòng {cur[0]} lần {cur[1]} {cur[2]} (dòng {where[cur]['head']}): đầu ra thiếu hay cắt cụt: cần đủ "
                    f"ba phần overhead, viewports, viewports GpuTimings, phần cuối đủ hàng M={VIEWPORTS} (có "
                    f"{gpu_rows}) [abba.sections]")

    def header(n, name, before, after):
        if part != before:
            fail(n, f"vòng {cur[0]} lần {cur[1]} {cur[2]}: dòng đầu phần `{name}` lặp lại hay sai chỗ (cần đúng một lần, "
                    f"{after}) [abba.sections]")

    def put(n, key, text):
        if key in runs[cur]:
            fail(n, f"vòng {cur[0]} lần {cur[1]} {cur[2]}: số đo {key} lặp lại (dòng {where[cur][key]})")
        try:
            value = decimal_value(text)
        except ValueError:
            fail(n, f"vòng {cur[0]} lần {cur[1]} {cur[2]}: số đo {key} không phải số thập phân: {text!r}")
        if not value > 0:
            fail(n, f"vòng {cur[0]} lần {cur[1]} {cur[2]}: số đo {key} phải dương: {text!r}")
        runs[cur][key] = value
        where[cur][key] = n

    def frame(n, item, text):
        if item in frames[cur]:
            fail(n, f"vòng {cur[0]} lần {cur[1]} {cur[2]}: dòng khung cuối {item} lặp lại")
        frames[cur][item] = text
        where[cur][item] = n

    def number(n, r, kind, name, text, positive=False):
        try:
            value = decimal_value(text)
        except ValueError:
            fail(n, f"vòng {r}: {name} của dòng {kind} không phải số thập phân không âm: {text!r}")
        if positive and not value > 0:
            fail(n, f"vòng {r}: {name} của dòng {kind} phải dương: {text!r}")
        return value

    n = 0
    open_round = None
    with read_text(path) as f:
        for n, line in enumerate(f, 1):
            if line.startswith("RUN_FAILED"):
                fail(n, f"lần chạy lỗi: {line.strip()}")
            if line.startswith("RUN_TIMEOUT"):
                fail(n, f"lần chạy quá hạn: {line.strip()}")
            m = CLK_LINE.match(line)
            if m:
                if clk is not None:
                    fail(n, f"dòng CLK_TCK lặp lại (dòng {clk[1]})")
                if snaps:
                    fail(n, "dòng CLK_TCK phải đứng trước vòng đầu tiên")
                value = int(m.group(1))
                if value <= 0:
                    fail(n, f"CLK_TCK phải dương: {value}")
                clk = (value, n)
                continue
            m = HEAD.match(line)
            if m:
                close_run(n)
                key = (int(m.group(1)), m.group(2), int(m.group(3)))
                if key in runs:
                    fail(n, f"vòng {key[0]}: nhãn trùng {key[1]} {key[2]} (đã có ở dòng {where[key]['head']})")
                if open_round != key[0]:
                    fail(n, f"lần chạy của vòng {key[0]} nằm ngoài khối của vòng {key[0]} (giữa dòng start và done)")
                order, first = orders.setdefault(key[0], (m.group(4), n))
                if order != m.group(4):
                    fail(n, f"vòng {key[0]}: thứ tự {m.group(4)} khác thứ tự {order} ở dòng {first}")
                cur = key
                runs[key], frames[key], where[key] = {}, {}, {"head": n}
                part, section, gpu_rows = None, None, []
                continue
            m = SPIN_LINE.match(line)
            if m:
                close_run(n)
                r = int(m.group(1))
                if r in spinners:
                    fail(n, f"vòng {r}: dòng spinners lặp lại (dòng {spinners[r][1]})")
                if r in snaps:
                    fail(n, f"vòng {r}: dòng spinners phải đứng trước dòng start")
                spinners[r] = (int(m.group(2)), n)
                cur = None
                continue
            if SNAP_PREFIX.match(line):
                close_run(n)
                m = SNAP_LINE.match(line)
                r = int(SNAP_PREFIX.match(line).group(1))
                if not m:
                    fail(n, f"vòng {r}: dòng ảnh chụp sai dạng (cần loadavg, uptime, cpu 8 cột, tree 4 cột): "
                            f"{line.strip()}")
                kind = m.group(2)
                load = number(n, r, kind, "loadavg", m.group(3))
                uptime = number(n, r, kind, "uptime", m.group(4), positive=True)
                cpu = [int(x) for x in m.group(5).split()]
                tree = [int(m.group(k)) for k in range(6, 10)]
                seen = snaps.setdefault(r, {})
                if kind in seen:
                    fail(n, f"vòng {r}: dòng {kind} lặp lại (dòng {seen[kind].line})")
                if kind == "done" and "start" not in seen:
                    fail(n, f"vòng {r}: dòng done trước dòng start")
                if kind == "start" and open_round is not None:
                    fail(n, f"vòng {r} bắt đầu khi vòng {open_round} chưa có dòng done [snap.order]")
                seen[kind] = Snap(load, uptime, cpu, tree, n)
                open_round = r if kind == "start" else None
                cur = None
                continue
            if line.startswith("=== ") or line.startswith("== "):
                close_run(n)
                cur = None
                continue
            if cur is None:
                continue
            # Ba phần của một lần chạy theo đúng thứ tự overhead → viewports → viewports GpuTimings, mỗi phần một lần
            # (b9 fix3: đột biến hoá tìm ra dòng đầu phần nhân đôi vẫn được nhận; b9 fix9, #176: phần overhead cũng phải
            # có dòng đầu phần, và `close_run` đòi đủ ba phần khi hết lần chạy) [abba.sections].
            if line.startswith("## overhead:"):
                header(n, "overhead", None, "ngay sau dòng đầu lần chạy")
                part = "overhead"
                continue
            if line.startswith("## viewports, mức GpuTimings"):
                header(n, "viewports, mức GpuTimings", "vp", "sau phần viewports")
                part = "vpgpu"
                continue
            if line.startswith("## viewports:"):
                header(n, "viewports", "overhead", "sau phần overhead")
                part, section = "vp", None
                continue
            m = LAST.match(line)
            if m:
                section = m.group(1)
                if part != "overhead" or section not in LEVELS:
                    fail(n, f"vòng {cur[0]} lần {cur[1]} {cur[2]}: dòng khung cuối lạ hay ngoài phần overhead: "
                            f"{line.strip()} [abba.sections]")
                frame(n, section, m.group(2))
                continue
            m = VP_LAST.match(line)
            if m:
                item = f"M{m.group(1)}"
                if part != "vp" or item not in FRAMES:
                    fail(n, f"vòng {cur[0]} lần {cur[1]} {cur[2]}: dòng khung cuối lạ hay ngoài phần viewports: "
                            f"{line.strip()} [abba.sections]")
                frame(n, item, m.group(2))
                continue
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            if part == "overhead":
                if len(cells) >= 2 and section is None and cells[0] in LEVELS:
                    put(n, "render:" + cells[0], cells[1])
                elif section in ("Timings", "GpuTimings") and len(cells) >= 3 and cells[0] == "encode":
                    put(n, "encode:" + section, cells[2])
            elif part == "vp" and cells and cells[0].startswith("M="):
                item = "M" + cells[0][2:]
                if item not in FRAMES or len(cells) < 9:
                    fail(n, f"vòng {cur[0]} lần {cur[1]} {cur[2]}: hàng viewports lạ: {line.strip()}")
                put(n, f"vp:render:{item}", cells[1])
                put(n, f"vp:render95:{item}", cells[2])
                put(n, f"vp:encode:{item}", cells[5])
            elif part == "vpgpu" and cells and cells[0].startswith("M="):
                gpu_rows.append(cells[0])
    close_run(n)
    where["eof"] = n
    return runs, frames, orders, snaps, where, clk, spinners


def validate(path, rounds, runs, frames, orders, snaps, where, clk, spinners=None):
    """Như RT1: đủ `rounds` vòng, mỗi vòng đủ sáu lần chạy theo lịch ABBA, mỗi lần đủ số đo và dòng khung cuối. Thêm:
    có đúng một dòng `CLK_TCK`; mỗi vòng đủ hai ảnh chụp; giữa start và done, uptime tăng và mọi bộ đếm (8 cột `cpu`,
    4 cột của cây bench) không giảm; `spinners` (log gauge) cho [snap.span]. Sai ⇒ `DataError`."""
    if clk is None:
        raise DataError(f"{path}:1: thiếu dòng CLK_TCK (run.sh ghi trước vòng đầu tiên)")
    extra = sorted(r for r in set(orders) | set(snaps) if not 0 <= r < rounds)
    if extra:
        r = extra[0]
        at = orders[r][1] if r in orders else min(s.line for s in snaps[r].values())
        raise DataError(f"{path}:{at}: vòng {r} ngoài {rounds} vòng đã cấu hình (0..{rounds - 1})")
    for r in range(rounds):
        for label in LABELS:
            for n in (1, 2):
                key = (r, label, n)
                if key not in runs:
                    at = orders[r][1] if r in orders else where["eof"]
                    raise DataError(f"{path}:{at}: vòng {r}: thiếu lần chạy {label} {n}")
                at = where[key]["head"]
                missing = [k for k in KEYS if k not in runs[key]]
                if missing:
                    raise DataError(f"{path}:{at}: vòng {r} lần {label} {n}: thiếu số đo {', '.join(missing)}")
                missing = [item for item in FRAMES if item not in frames[key]]
                if missing:
                    raise DataError(
                        f"{path}:{at}: vòng {r} lần {label} {n}: thiếu dòng khung cuối {', '.join(missing)}")
        for kind in ("start", "done"):
            if kind not in snaps.get(r, {}):
                at = orders[r][1] if r in orders else where["eof"]
                raise DataError(f"{path}:{at}: vòng {r}: thiếu dòng ảnh chụp {kind}")
        start, done = snaps[r]["start"], snaps[r]["done"]
        if not done.uptime > start.uptime:
            raise DataError(f"{path}:{done.line}: vòng {r}: uptime không tăng ({start.uptime} → {done.uptime})")
        for name, a, b in (("cpu", start.cpu, done.cpu), ("tree", start.tree, done.tree)):
            if any(y < x for x, y in zip(a, b)):
                raise DataError(f"{path}:{done.line}: vòng {r}: bộ đếm {name} giảm ({a} → {b})")
        want = schedule(r)
        declared, at = orders[r]
        if declared != ",".join(want):
            raise DataError(f"{path}:{at}: vòng {r}: thứ tự khai báo {declared} khác lịch ABBA {','.join(want)}")
        actual = sorted((where[(r, label, n)]["head"], label, n) for label in LABELS for n in (1, 2))
        for pos, (head, label, n) in enumerate(actual):
            need = (want[pos], want[:pos + 1].count(want[pos]))
            if (label, n) != need:
                raise DataError(f"{path}:{head}: vòng {r}: lần chạy thứ {pos + 1} là {label} {n}, lịch ABBA cần "
                                f"{need[0]} {need[1]}")
    check_snapshots(path, snaps, clk, rounds, spinners)


def busy(cpu):
    """Tick bận của dòng `cpu`: tám cột trừ idle (cột 4) và iowait (cột 5)."""
    return sum(cpu) - cpu[3] - cpu[4]


# Ảnh chụp như máy thật (b9 fix3, phần B: định luật đột biến tìm ra; chung ABBA, kiểm thước đo và `path`). Một trường
# ảnh chụp hỏng mà vẫn đúng dạng làm `tải_ngoài` của vòng nhỏ đi, nên vòng bị loại vì tải thành vòng sạch và kết luận
# có thể TỐT LÊN. Bốn ô E:
# - [snap.clk] CLK_TCK = 100: `getconf CLK_TCK` (USER_HZ) của Linux trên x86_64 và aarch64 luôn là 100;
# - [snap.tree] Δcây bench ≤ Δbusy mỗi vòng: CPU của cây bench nằm trong busy của /proc/stat;
# - [snap.order] giữa hai vòng liền nhau, uptime và mọi bộ đếm (8 cột `cpu`, 4 cột cây) không lùi (done vòng r ≤ start
#   vòng r + 1): cùng máy, cùng shell run.sh suốt lượt;
# - [snap.cpus] số CPU suy ra n = Σ tick tám cột / (Δt · CLK_TCK) gần một số nguyên k ≥ 1 (|n − k| ≤ 2 % k) và k như
#   nhau ở mọi vòng (máy không đổi số CPU giữa lượt). Log thật: n = 27,915..27,982 (k = 28) ở mọi lượt b9.
# Còn lại một chỗ không kiểm được: giá trị đầu (ảnh chụp start vòng đầu) của 4 cột cây bench không có mốc trước; xem
# `LEGIT_BETTER` của test_property.py.
# b9 fix6 (mục 3 của QC pathb9-fix5: log ghép vòng 0..3 của lượt 1 với vòng 4..7 của lượt 2 từng được nhận) thêm ô thứ
# năm:
# - [snap.gap] giữa hai vòng liền nhau, uptime(start vòng r + 1) − uptime(done vòng r) ≤ `ROUND_GAP_MAX` = 10 s. Giữa hai
#   ảnh chụp đó run.sh chỉ `touch` gốc cây (gauge thêm: dừng tiến trình bận cũ, khởi tiến trình bận mới, `sleep 2`).
#   Đo trên log thật của 9 lượt b9 (`off1`, `off2`, `off2b`, `auto1`, `gauge`, `p1`, `p2`, `pfix1`, `pfix2`; 113
#   khoảng): ABBA và path 0,00..0,01 s (108 khoảng), gauge 2,00..2,01 s (5 khoảng); mỗi vòng dài 158,95..173,60 s. Trần
#   10 s gấp 5 lần khoảng lớn nhất đã thấy. Ở chỗ ghép vòng r → r + 1 của một log ghép từ lượt X (vòng ≤ r) và lượt Y
#   (vòng > r) cùng máy, cùng lần khởi động: Y chạy sau X ⇒ khoảng ≥ thời gian dựng của Y cộng r + 1 vòng của Y
#   (> 158 s; thực tế hàng giờ) ⇒ [snap.gap]; Y chạy trước X ⇒ uptime lùi ⇒ [snap.order].
# b9 fix7 (mục 2 của QC pathb9-fix6 r2: log thật `off1` + `off2` ghép, phần sau dịch uptime và 4 cột cây một hằng, không
# sửa bộ đếm cpu nào, lọt [snap.order] và [snap.gap] ở 23/23 điểm cắt) thêm ô thứ sáu:
# - [snap.span] qua khoảng giữa hai vòng (done vòng r → start vòng r + 1), bộ đếm liền với uptime như trong vòng:
#   (a) Σ tick tám cột tăng k · CLK_TCK · Δuptime, sai số tuyệt đối ≤ k · CLK_TCK · `SPAN_SLACK` (0,1 s), k của
#   [snap.cpus]: mỗi CPU, bận hay rảnh, cộng đúng CLK_TCK tick mỗi giây. Log thật (9 lượt, 113 khoảng, k = 28): lệch
#   −27..+12 tick (≤ 0,01 s, độ phân giải của uptime và thời gian giữa hai lần đọc /proc), trần 280 tick gấp 10 lần; ở
#   chỗ ghép của QC Σ tick lệch 12 888 844..12 945 759 tick (Y chạy sau X ≥ 756 s; ≥ 4,6 · 10⁴ lần trần) ⇒ từ chối;
#   (b) Σ 4 cột cây bench tăng ≤ `TREE_GAP_TICKS` (10) tick: giữa hai vòng shell run.sh chỉ `touch` (log thật ABBA, path:
#   0..2 tick). Ngoại lệ gauge: sau vòng có k_bận > 0 tiến trình bận, run.sh `kill` + `wait` chúng nên cutime của
#   shell nhận CPU của chúng (log thật: 16 713..33 757 tick). Mỗi tiến trình bận một luồng dùng ≤ một CPU suốt đời
#   nó: sinh sau ảnh chụp done của vòng r − 1 (vòng 0: không có mốc, lấy start vòng 0 trừ `ROUND_GAP_MAX`), chết trước
#   ảnh chụp start vòng r + 1 ⇒ trần k_bận · CLK_TCK · (uptime start r + 1 − mốc sinh) + 10 (log thật: dư 203..405
#   tick, ≈ k_bận · 2 s của `sleep 2`).
# Còn lọt: log ghép mà phần sau được dịch MỘT hằng ở CẢ uptime, 8 cột cpu và 4 cột cây của mọi ảnh chụp (sửa có chủ
# đích mọi ảnh chụp của phần ghép, như giả KIT_META); ô ảnh chụp không phân biệt được với một lượt thật.
CLK_TCK_LINUX = 100
CPUS_TOLERANCE = Fraction(2, 100)
ROUND_GAP_MAX = Fraction(10)
SPAN_SLACK = Fraction(1, 10)
TREE_GAP_TICKS = 10


def check_snapshots(path, snaps, clk, rounds, spinners=None):
    """[snap.clk], [snap.tree], [snap.order], [snap.gap], [snap.cpus] rồi [snap.span] trên ảnh chụp của `rounds` vòng (đã
    có đủ start/done, uptime tăng, bộ đếm không giảm trong vòng). `clk = (CLK_TCK, dòng)`; `spinners[vòng] = (k_bận,
    dòng)` của log gauge (thiếu ⇒ 0). Sai ⇒ `DataError`."""
    if clk[0] != CLK_TCK_LINUX:
        raise DataError(f"{path}:{clk[1]}: CLK_TCK {clk[0]}, cần {CLK_TCK_LINUX} (USER_HZ của Linux) [snap.clk]")
    spinners = spinners or {}
    prev, cpus = None, None
    for r in range(rounds):
        start, done = snaps[r]["start"], snaps[r]["done"]
        if prev is not None and (start.uptime < prev.uptime or any(
                b < a for a, b in zip(prev.cpu + prev.tree, start.cpu + start.tree))):
            raise DataError(f"{path}:{start.line}: vòng {r}: uptime hay bộ đếm lùi so với ảnh chụp done của vòng "
                            f"{r - 1} (dòng {prev.line}) [snap.order]")
        if prev is not None and start.uptime - prev.uptime > ROUND_GAP_MAX:
            raise DataError(f"{path}:{start.line}: vòng {r}: ảnh chụp start cách ảnh chụp done của vòng {r - 1} (dòng "
                            f"{prev.line}) {num(start.uptime - prev.uptime, '.2f')} s > {ROUND_GAP_MAX} s; giữa hai vòng "
                            f"run.sh chỉ `touch` (gauge thêm `sleep 2`), nên đây là log ghép từ hai lượt [snap.gap]")
        dbusy, dtree = busy(done.cpu) - busy(start.cpu), sum(done.tree) - sum(start.tree)
        if dtree > dbusy:
            raise DataError(f"{path}:{done.line}: vòng {r}: Δcây bench {dtree} tick > Δbusy {dbusy} tick (CPU của cây "
                            f"bench nằm trong busy) [snap.tree]")
        prev = done
        n = Fraction(sum(done.cpu) - sum(start.cpu), clk[0]) / (done.uptime - start.uptime)
        k = int(n + Fraction(1, 2))  # số nguyên gần nhất, nửa làm tròn lên (n ≥ 0)
        if k < 1 or abs(n - k) > CPUS_TOLERANCE * k or (cpus is not None and k != cpus[0]):
            want = "" if cpus is None else f", vòng {cpus[1]} có {cpus[0]}"
            raise DataError(f"{path}:{done.line}: vòng {r}: số CPU suy ra Σ tick / (Δt · CLK_TCK) = {num(n, '.3f')} "
                            f"không gần một số nguyên ≥ 1 như nhau ở mọi vòng (sai số ≤ 2 %{want}) [snap.cpus]")
        cpus = cpus or (k, r)
    # Lượt thứ hai, sau khi k đã như nhau ở mọi vòng: khoảng giữa hai vòng dùng k đó.
    for r in range(1, rounds):
        check_span(path, snaps, r, cpus[0], clk[0], spinners.get(r - 1, (0, None))[0])


def check_span(path, snaps, r, k, clk, spin):
    """[snap.span] của khoảng giữa ảnh chụp done vòng r − 1 và start vòng r (xem chú thích trên `CLK_TCK_LINUX`): `k` số
    CPU của [snap.cpus], `clk` CLK_TCK, `spin` số tiến trình bận của vòng r − 1 (gauge; còn lại 0). Sai ⇒ `DataError`."""
    prev, start = snaps[r - 1]["done"], snaps[r]["start"]
    dt = start.uptime - prev.uptime
    ticks = sum(start.cpu) - sum(prev.cpu)
    want, slack = k * clk * dt, k * clk * SPAN_SLACK
    if abs(ticks - want) > slack:
        raise DataError(f"{path}:{start.line}: vòng {r}: từ ảnh chụp done của vòng {r - 1} (dòng {prev.line}), Σ tick tám "
                        f"cột tăng {ticks}, còn {k} CPU · CLK_TCK · Δuptime {num(dt, '.2f')} s = {num(want, '.0f')} (sai "
                        f"số ≤ {num(slack, '.0f')} tick, tức {num(SPAN_SLACK, '.1f')} s): bộ đếm cpu không liền với "
                        f"uptime qua khoảng giữa hai vòng, log ghép hay bị sửa [snap.span]")
    dtree = sum(start.tree) - sum(prev.tree)
    cap = TREE_GAP_TICKS
    if spin:
        born = snaps[r - 2]["done"].uptime if r >= 2 else snaps[0]["start"].uptime - ROUND_GAP_MAX
        cap += spin * clk * (start.uptime - born)
    if dtree > cap:
        why = (f"thu hồi {spin} tiến trình bận, mỗi tiến trình ≤ một CPU từ lúc sinh" if spin else
               "giữa hai vòng run.sh chỉ `touch`")
        raise DataError(f"{path}:{start.line}: vòng {r}: từ ảnh chụp done của vòng {r - 1} (dòng {prev.line}), cây bench "
                        f"tăng {dtree} tick > trần {num(cap, '.0f')} tick ({why}): log ghép hay bị sửa [snap.span]")


Load = namedtuple("Load", "external raw seconds bench busy")


def round_load(snap, clk):
    """`Load` của một vòng: `external` = tải_ngoài (lõi), `raw` = loadavg 1 phút lớn nhất của start/done (chỉ báo
    cáo), `seconds` = Δt, `bench` = CPU của cây bench chia Δt (lõi), `busy` = Δbusy chia Δt (lõi)."""
    start, done = snap["start"], snap["done"]
    dt = done.uptime - start.uptime
    dbusy = Fraction(busy(done.cpu) - busy(start.cpu), clk)
    dtree = Fraction(sum(done.tree) - sum(start.tree), clk)
    return Load((dbusy - dtree) / dt, max(start.loadavg, done.loadavg), dt, dtree / dt, dbusy / dt)


def quantile(xs, q):
    """Phân vị nội suy tuyến tính (kiểu 7); với `xs` và `q` hữu tỉ thì kết quả chính xác."""
    xs = sorted(xs)
    pos = (len(xs) - 1) * q
    lo = int(pos)
    hi = min(lo + 1, len(xs) - 1)
    return xs[lo] + (xs[hi] - xs[lo]) * (pos - lo)


def noisy(vals):
    return abs(vals[0] - vals[1]) / min(vals) > NOISE_Q


def loaded(load):
    """Vòng bị loại vì tải: `tải_ngoài >= LOAD` (không dùng loadavg thô)."""
    return load.external >= LOAD_Q


def compare(runs, loads, rounds, x, y, key):
    """[(vòng, chênh %, nhiễm?, mean X, mean Y)] của mọi vòng."""
    out = []
    for r in rounds:
        xs = [runs[(r, x, n)][key] for n in (1, 2)]
        ys = [runs[(r, y, n)][key] for n in (1, 2)]
        mx, my = (xs[0] + xs[1]) / 2, (ys[0] + ys[1]) / 2
        out.append((r, (mx / my - 1) * 100, noisy(xs) or noisy(ys) or loaded(loads[r]), mx, my))
    return out


# Tóm tắt một lượt cho một số đo (chỉ vòng sạch): số vòng sạch A/B, A/A'; trung vị A/B; IQR A/A'; |chênh| lớn nhất A/A'.
Summary = namedtuple("Summary", "n_ab n_aa med_ab q25_aa q75_aa max_aa")


def summarize(ab, aa):
    """`Summary` từ danh sách chênh % của vòng sạch A/B (`ab`) và A/A' (`aa`). Rỗng ⇒ trường số là `None`."""
    return Summary(
        len(ab), len(aa),
        statistics.median(ab) if ab else None,
        quantile(aa, QUARTER) if aa else None,
        quantile(aa, THREE_QUARTERS) if aa else None,
        max(abs(d) for d in aa) if aa else None,
    )


def enough_rounds(s):
    return s.n_ab >= MIN_CLEAN and s.n_aa >= MIN_CLEAN


def resolved(s):
    """Lượt đủ phân giải: ≥ 8 vòng sạch ở A/B và ở A/A', IQR của A/A' nằm trọn trong ±2 %."""
    return enough_rounds(s) and -BUDGET_Q <= s.q25_aa and s.q75_aa <= BUDGET_Q


def verdict(summaries):
    """Kết luận 7.3 cho một số đo từ tóm tắt của đúng `RUNS` lượt, xét từ trên xuống."""
    if len(summaries) != RUNS:
        raise ValueError(f"cần đúng {RUNS} lượt, có {len(summaries)}")
    if all(resolved(s) and s.med_ab > BUDGET_Q for s in summaries):
        return FAIL
    if all(enough_rounds(s) and s.med_ab > BUDGET_Q and s.med_ab > s.max_aa for s in summaries):
        return FAIL
    if all(resolved(s) and s.med_ab <= BUDGET_Q for s in summaries):
        return PASS
    return INSUFFICIENT


def overall(verdicts):
    """Mức xấu nhất trong các kết luận."""
    return next(v for v in SEVERITY if v in verdicts)


def run_summaries(runs, loads, rounds):
    """`{số đo bị ràng buộc: Summary}` của một lượt."""
    out = {}
    for key in BOUND:
        ab = [d for _, d, bad, _, _ in compare(runs, loads, rounds, "A", "B", key) if not bad]
        aa = [d for _, d, bad, _, _ in compare(runs, loads, rounds, "A", "A2", key) if not bad]
        out[key] = summarize(ab, aa)
    return out


def row(key, rows, excluded):
    if not rows:
        return f"| {key} | 0 | — | — | — | — | — | {excluded} |"
    diffs = [d for _, d, _, _, _ in rows]
    slower = sum(d > 0 for d in diffs)
    mx = statistics.median([m for _, _, _, m, _ in rows])
    my = statistics.median([m for _, _, _, _, m in rows])
    return (
        f"| {key} | {len(diffs)} | {num(statistics.median(diffs), '+.2f')} | "
        f"{num(quantile(diffs, QUARTER), '+.2f')}..{num(quantile(diffs, THREE_QUARTERS), '+.2f')} | "
        f"{num(min(diffs), '+.2f')}..{num(max(diffs), '+.2f')} | "
        f"{slower}/{len(diffs)} | {num(mx, '.3f')} / {num(my, '.3f')} | {excluded} |"
    )


def counter_mismatches(path, frames, where):
    """Thông báo cho mỗi mục mà dòng khung cuối khác nhau giữa các lần chạy cùng mã (A với A2, B với B)."""
    out = []
    for group in (("A", "A2"), ("B",)):
        for item in FRAMES:
            seen = {}
            for key, f in sorted(frames.items()):
                if key[1] in group:
                    seen.setdefault(f[item], []).append(key)
            if len(seen) > 1:
                for text, keys in seen.items():
                    places = ", ".join(f"{path}:{where[k][item]} (vòng {k[0]} lần {k[1]} {k[2]})" for k in keys[:5])
                    more = f" và {len(keys) - 5} lần khác" if len(keys) > 5 else ""
                    out.append(f"{'/'.join(group)} {item}: `{text}` ở {len(keys)} lần chạy: {places}{more}")
    return out


def ab_differences(frames):
    """Mục mà dòng khung cuối của A khác của B (chỉ khi mỗi bên đã đồng nhất): `[(mục, A, B)]`."""
    out = []
    for item in FRAMES:
        a = {f[item] for k, f in frames.items() if k[1] == "A"}
        b = {f[item] for k, f in frames.items() if k[1] == "B"}
        if len(a) == 1 and len(b) == 1 and a != b:
            out.append((item, a.pop(), b.pop()))
    return out


# --- Metadata của lượt đo (b9 fix5, mục chặn 2 của Codex) ------------------------------------------------------------
# Trước fix5, `load_abba` chỉ phân biệt log có dòng spinners: một log `Off` hợp lệ được nhận làm kết luận `Auto`
# (`--verdict-one` luôn in tiêu đề `Auto`), và log `Off` ghép với log `Auto` (hay log của hai cặp SHA, hai kit khác nhau)
# thành "hai lượt" của `--verdict`. run.sh nay ghi ở đầu log bench một dòng `KIT_META` (hàm `kit_meta` của run.sh); mọi
# chế độ đòi và kiểm nó. Mã luật trong ngoặc vuông ở cuối thông báo.
META_RULES = {
    "meta.missing": "log có dòng KIT_META (run.sh từ b9 fix5); thiếu ⇒ không kết luận; log lịch sử chỉ đọc qua "
                    "--legacy-log, kết quả không dùng nghiệm thu",
    "meta.lines": "đúng một dòng KIT_META, đứng trước mọi dòng cấu trúc (OTHERS_*, CLK_TCK, spinners, ảnh chụp, đầu lần "
                  "chạy hay phần)",
    "meta.fields": "đúng tập trường meta, mode, config, a, b, tools, kit, fr, inputs, rounds, mỗi trường một lần, đúng miền "
                   "(meta = 2, từ b9 fix8; SHA 40 chữ số hex thường; kit, fr, inputs 64 chữ số hex thường; rounds nguyên dương viết chuẩn)",
    "meta.mode": "mode của log = chế độ của parser (abba: báo cáo, --verdict, --verdict-one; gauge; path)",
    "meta.config": "cấu hình hợp với mode và với kết luận: --verdict Off, --verdict-one Auto, --gauge Off, path path",
    "meta.commits": "abba, gauge: b là SHA và a ≠ b; path: b = -",
    "meta.rounds": "rounds của metadata = --rounds",
    "meta.kit": "kit của log = kit của chính parser này (băm `KIT_FILES` cạnh parse.py, như `kit_meta` của run.sh); khác "
                "⇒ từ chối; --allow-kit-mismatch chỉ đọc để đối chiếu (cảnh báo, EVIDENCE=kit-mismatch, dòng máy đọc "
                "`KIT-MISMATCH ` không có `=`, mã 5/6, không bao giờ 0)",
    "meta.same": "hai lượt của một kết luận cùng mọi trường: cấu hình, cặp SHA, công cụ, kit, frame_report.rs, đầu vào "
                 "thật của nhị phân (inputs), số vòng",
    "meta.legacy": "--legacy-log chỉ cho log KHÔNG có KIT_META",
}
META_FIELDS = ["meta", "mode", "config", "a", "b", "tools", "kit", "fr", "inputs", "rounds"]
# Tệp của kit tính vào băm kit, đúng thứ tự `KIT_FILES` của run.sh (test_parse.py so hai danh sách).
KIT_FILES = ["inputs.py", "parse.py", "prepare.sh", "probe_frame.rs", "probe_tess.rs", "run.sh", "test_inputs.py",
             "test_parse.py", "test_property.py"]
META_MODES = {"abba": ("Off", "Auto"), "gauge": ("Off",), "path": ("path",)}
SHA_HEX = re.compile(r"[0-9a-f]{40}")
KIT_HEX = re.compile(r"[0-9a-f]{64}")
# Số vòng (KIT_META và `--rounds`): chữ số ASCII, không có số 0 đứng đầu (b9 fix6: `[0-9]`, không `\d` Unicode).
ROUNDS_TEXT = re.compile(r"[1-9][0-9]*")
LEGACY_LABEL = re.compile(r"[A-Za-z0-9][A-Za-z0-9._+-]*")
# Trạng thái của một lần gọi `main` (đặt và trả lại trong `main`): nhãn `--legacy-log` hay None; có `--allow-kit-mismatch`
# không; các log có kit khác kit của parser (chỉ khi được cho phép); byte của các log đã đọc (`read_log`), None ngoài
# `main`.
_RUN = {"legacy": None, "allow_kit": False, "kit_mismatch": [], "logs": None}
# Mã thoát của lượt lịch sử = mã gốc (0, 1) + 3 (b9 fix6).
LEGACY_EXIT = 3
# Mã thoát khi kit của log khác kit của parser (`--allow-kit-mismatch`) = mã gốc (0, 1) + 5 (b9 fix7).
KIT_MISMATCH_EXIT = 5


def _meta_value(name, text):
    """Miền của một trường KIT_META. Sai ⇒ `ValueError`."""
    if name == "meta":
        ok = text == "2"
    elif name == "mode":
        ok = text in META_MODES
    elif name == "config":
        ok = text in ("Off", "Auto", "path")
    elif name in ("a", "tools"):
        ok = bool(SHA_HEX.fullmatch(text))
    elif name == "b":
        ok = text == "-" or bool(SHA_HEX.fullmatch(text))
    elif name in ("kit", "fr", "inputs"):
        ok = bool(KIT_HEX.fullmatch(text))
    else:  # rounds
        ok = bool(ROUNDS_TEXT.fullmatch(text))
    if not ok:
        raise ValueError(f"giá trị {text!r} ngoài miền của {name}")
    return text


def is_structural(line):
    """Dòng cấu trúc của log bench (KIT_META phải đứng trước mọi dòng này)."""
    return any(rx.match(line) for rx in (OTHERS_LINE, CLK_LINE, SPIN_LINE, SNAP_PREFIX, HEAD, PATH_HEAD))


def read_meta(path):
    """Dòng KIT_META của log: `(trường → chữ, số dòng)`, hay None khi log không có dòng nào bắt đầu bằng `KIT_META`.
    Sai dạng, lặp, đứng sau dòng cấu trúc ⇒ `DataError` [meta.lines] / [meta.fields]."""
    found, first = [], None
    with read_text(path) as f:
        for n, line in enumerate(f, 1):
            if line.startswith("KIT_META"):
                found.append((n, line.rstrip()))
            elif first is None and is_structural(line):
                first = n
    if not found:
        return None
    if len(found) > 1:
        raise DataError(f"{path}:{found[1][0]}: dòng KIT_META lặp lại (dòng {found[0][0]}) [meta.lines]")
    n, text = found[0]
    if first is not None and n > first:
        raise DataError(f"{path}:{n}: dòng KIT_META phải ở đầu log, trước mọi dòng cấu trúc (dòng {first}) [meta.lines]")
    if not text.startswith("KIT_META "):
        raise DataError(f"{path}:{n}: dòng KIT_META sai dạng: {text!r} [meta.lines]")
    fields = {}
    for item in text[len("KIT_META "):].split(" "):
        k, eq, v = item.partition("=")
        if not eq or k not in META_FIELDS:
            raise DataError(f"{path}:{n}: KIT_META: mục lạ hay sai dạng {item!r} [meta.fields]")
        if k in fields:
            raise DataError(f"{path}:{n}: KIT_META: trường {k} lặp lại [meta.fields]")
        try:
            fields[k] = _meta_value(k, v)
        except ValueError as e:
            raise DataError(f"{path}:{n}: KIT_META: {e} [meta.fields]") from None
    missing = [k for k in META_FIELDS if k not in fields]
    if missing:
        raise DataError(f"{path}:{n}: KIT_META: thiếu trường {', '.join(missing)} [meta.fields]")
    fields["line"] = n
    return fields


def check_meta(path, mode, configs, rounds_wanted):
    """Metadata của một log cho chế độ `mode` của parser, cấu hình trong `configs`, `rounds_wanted` vòng. Trả dict trường
    (thêm `line`), hay None khi đọc log lịch sử (`--legacy-log`). Sai ⇒ `DataError` (mã luật `META_RULES`)."""
    meta = read_meta(path)
    if _RUN["legacy"] is not None:
        if meta is not None:
            raise DataError(f"{path}:{meta['line']}: log có dòng KIT_META: đọc như log thường, không dùng --legacy-log "
                            f"[meta.legacy]")
        return None
    if meta is None:
        raise DataError(f"{path}:1: thiếu dòng KIT_META (metadata run.sh ghi ở đầu log bench từ b9 fix5): không kiểm được "
                        f"cấu hình, cặp SHA, phiên bản kit ⇒ không kết luận. Log đo trước b9 fix5: đọc bằng --legacy-log "
                        f"NHÃN, kết quả là lịch sử, không dùng nghiệm thu [meta.missing]")
    n = meta["line"]
    if meta["mode"] != mode:
        raise DataError(f"{path}:{n}: log của MODE={meta['mode']}, chế độ này cần MODE={mode} [meta.mode]")
    if meta["config"] not in META_MODES[mode] or meta["config"] not in configs:
        raise DataError(f"{path}:{n}: cấu hình {meta['config']}, kết luận này cần {' hay '.join(configs)} [meta.config]")
    if mode == "path":
        if meta["b"] != "-":
            raise DataError(f"{path}:{n}: log path không có cây B, cần b=- (có {meta['b']}) [meta.commits]")
    elif meta["b"] == "-" or meta["b"] == meta["a"]:
        raise DataError(f"{path}:{n}: log {mode} cần SHA của B khác SHA của A (a={meta['a']}, b={meta['b']}) "
                        f"[meta.commits]")
    if int(meta["rounds"]) != rounds_wanted:
        raise DataError(f"{path}:{n}: metadata ghi {meta['rounds']} vòng, --rounds là {rounds_wanted} [meta.rounds]")
    own = own_kit_hash()
    if meta["kit"] != own:
        if not _RUN["allow_kit"]:
            have = "không tính được (thiếu tệp kit cạnh parse.py)" if own is None else f"`{own}`"
            raise DataError(f"{path}:{n}: kit của lượt đo {meta['kit']} khác kit của parser này ({have}): kết luận phải "
                            f"do đúng parser của kit đã đo; đọc bằng parse.py của cây đo (changes/WP-PATH-perf của cây "
                            f"prepare.sh dựng), hay của `git -c core.autocrlf=false worktree add <thư mục> "
                            f"{meta['tools']}` (SHA `tools` của KIT_META) [meta.kit]")
        if (path, meta["kit"]) not in _RUN["kit_mismatch"]:
            _RUN["kit_mismatch"].append((path, meta["kit"]))
            print(f"CẢNH BÁO: {path}: kit của lượt đo {meta['kit']} khác kit của parser này ({own}); chỉ đọc để đối "
                  f"chiếu vì --allow-kit-mismatch, kết quả KHÔNG phải kết luận", file=sys.stderr)
    return meta


def own_kit_hash():
    """Băm kit của CHÍNH parser này (b9 fix6, mục 5 của QC pathb9-fix5): SHA-256 của các dòng `<tên> <SHA-256 của tệp>\\n`
    theo `KIT_FILES`, đọc từ thư mục chứa parse.py, đúng như `kit_meta` của run.sh tính cho dòng `kit=`. None khi thiếu
    hay không đọc được một tệp. Tính một lần cho mỗi thư mục (một tiến trình đọc một kit)."""
    folder = os.path.dirname(os.path.abspath(__file__))
    if folder not in _KIT_CACHE:
        lines = []
        try:
            for name in KIT_FILES:
                with open(os.path.join(folder, name), "rb") as f:
                    lines.append(f"{name} {hashlib.sha256(f.read()).hexdigest()}\n")
            _KIT_CACHE[folder] = hashlib.sha256("".join(lines).encode()).hexdigest()
        except OSError:
            _KIT_CACHE[folder] = None
    return _KIT_CACHE[folder]


_KIT_CACHE = {}


def same_meta(paths, metas):
    """Hai lượt của một kết luận: cùng mọi trường KIT_META. Sai ⇒ `DataError` [meta.same]. Log lịch sử: không kiểm được
    (không có metadata)."""
    if metas[0] is None:
        return
    for path, meta in zip(paths[1:], metas[1:]):
        diff = [k for k in META_FIELDS if meta[k] != metas[0][k]]
        if diff:
            parts = ", ".join(f"{k} {metas[0][k]} ≠ {meta[k]}" for k in diff)
            raise DataError(f"{path}:{meta['line']}: metadata khác lượt 1 ({paths[0]}): {parts}; hai lượt của một kết "
                            f"luận phải cùng cấu hình, cùng cặp SHA, cùng kit, cùng đầu vào (khác `inputs`: so các dòng KIT_INPUT "
                            f"trong hai đầu ra của run.sh) [meta.same]")


def meta_text(meta):
    """Dòng tiêu đề của một lượt, lấy từ metadata."""
    if meta is None:
        return (f"Metadata: KHÔNG CÓ (log lịch sử `{_RUN['legacy']}`, đọc bằng `--legacy-log`): cấu hình, cặp SHA, "
                f"phiên bản kit không kiểm được.")
    b = "— (không có cây B)" if meta["b"] == "-" else f"`{meta['b']}`"
    own = own_kit_hash()
    kit = ("(= kit của parser này)" if meta["kit"] == own else
           f"(KHÁC kit của parser này `{own}`: cho qua vì --allow-kit-mismatch, KHÔNG phải kết luận của kit đã đo)")
    return (f"Metadata (`KIT_META`): MODE `{meta['mode']}`, cấu hình `{meta['config']}`, A `{meta['a']}`, B {b}, "
            f"công cụ `{meta['tools']}`, kit `{meta['kit']}` {kit}, frame_report.rs `{meta['fr']}`, "
            f"đầu vào `{meta['inputs']}`, {meta['rounds']} vòng.")


def config_name(meta):
    return "cấu hình không rõ (log lịch sử)" if meta is None else f"cấu hình `{meta['config']}`"


def load_and_check(path, rounds_wanted, mode="abba", configs=("Off", "Auto")):
    """Đọc và kiểm một log (kể cả KIT_META theo `mode`, `configs`); trả `(runs, frames, orders, loads, where, spinners)`
    với `loads[vòng] = Load`."""
    check_meta(path, mode, configs, rounds_wanted)
    runs, frames, orders, snaps, where, clk, spinners = parse(path)
    validate(path, rounds_wanted, runs, frames, orders, snaps, where, clk, spinners)
    machine_check(path, snaps)
    loads = {r: round_load(snaps[r], clk[0]) for r in range(rounds_wanted)}
    return runs, frames, orders, loads, where, spinners


def machine_block(lines):
    """Dòng máy đọc (`VERDICT_KEY`, `PATH_KEY`, `GAUGE_*`, ...) trong một khối mã riêng SAU bảng Markdown (b9 fix3, mục
    10 của Codex pathb9-r3): không xen giữa các hàng của bảng. Trả danh sách dòng để in. Log lịch sử (`--legacy-log`):
    mỗi dòng thành `legacy_line(dòng)`, để không dòng nào đọc được như kết luận nghiệm thu. Kit của log khác kit của
    parser (`--allow-kit-mismatch`, b9 fix7): mỗi dòng thành `kit_mismatch_line(dòng)`, cùng lý do. Mọi chế độ kiểm
    metadata của mọi log trước khi in bảng nào, nên danh sách kit khác đã đủ khi tới đây."""
    if _RUN["legacy"] is not None:
        lines = [legacy_line(line) for line in lines]
    elif _RUN["kit_mismatch"]:
        lines = [kit_mismatch_line(line) for line in lines]
    return ["", "```text"] + lines + ["```"]


def legacy_line(line):
    """Dòng máy đọc của log lịch sử (b9 fix6, mục 4 của QC pathb9-fix5): `LEGACY ` + dòng, mọi `=` thành `: `. Bản fix5
    (`LEGACY_VERDICT=ĐẠT`) còn chứa `VERDICT=`, nên bộ đọc không neo đầu dòng (`VERDICT=(\\S+)`) lấy được `ĐẠT`."""
    return "LEGACY " + line.replace("=", ": ")


def kit_mismatch_line(line):
    """Dòng máy đọc khi kit của log khác kit của parser (b9 fix7, mục 1 của QC pathb9-fix6 r2): `KIT-MISMATCH ` + dòng,
    mọi `=` thành `: `. Bản fix6 giữ nguyên `VERDICT=ĐẠT` và mã 0, trong khi WP-PATH.md mục 10 định nghĩa ĐẠT khi và chỉ
    khi `VERDICT=ĐẠT`: kết luận của một parser khác kit đã đo."""
    return "KIT-MISMATCH " + line.replace("=", ": ")


def fmt(value, spec="+.2f"):
    return "—" if value is None else num(value, spec)


def print_load_table(loads, rounds, spinners=None):
    print("| vòng | " + ("tiến trình bận | " if spinners is not None else "")
          + "tải_ngoài (lõi) | loadavg thô | Δt s | CPU bench (lõi) | busy (lõi) | loại vì tải |")
    print("|---:|" + ("---:|" if spinners is not None else "") + "---:|---:|---:|---:|---:|---|")
    for r in rounds:
        ld = loads[r]
        spin = f"{spinners[r][0]} | " if spinners is not None else ""
        print(f"| {r} | {spin}{num(ld.external, '.3f')} | {num(ld.raw, '.2f')} | {num(ld.seconds, '.1f')} | "
              f"{num(ld.bench, '.3f')} | {num(ld.busy, '.3f')} | {'có' if loaded(ld) else 'không'} |")


def print_rule_table(summaries):
    print("| số đo | vòng sạch A/B | trung vị A/B % | vòng sạch A/A' | IQR A/A' % | max abs A/A' % | đủ phân giải |")
    print("|---|---:|---:|---:|---:|---:|---|")
    for key in BOUND:
        s = summaries[key]
        iqr = "—" if s.q25_aa is None else f"{num(s.q25_aa, '+.2f')}..{num(s.q75_aa, '+.2f')}"
        print(f"| {key} | {s.n_ab} | {fmt(s.med_ab)} | {s.n_aa} | {iqr} | {fmt(s.max_aa, '.2f')} | "
              f"{'có' if resolved(s) else 'không'} |")


def load_abba(path, rounds_wanted, configs=("Off", "Auto")):
    """`load_and_check` cho log ABBA (KIT_META mode `abba`, cấu hình trong `configs`): thêm lỗi khi log có dòng spinners
    (log của `MODE=gauge`)."""
    data = load_and_check(path, rounds_wanted, "abba", configs)
    spinners = data[5]
    if spinners:
        _, line = min(spinners.values(), key=lambda v: v[1])
        raise DataError(f"{path}:{line}: log ABBA có dòng spinners (log của MODE=gauge?)")
    return data


def report(path, rounds_wanted, rows, configs=("Off", "Auto")):
    """Báo cáo một lượt (như RT1, đại lượng tải mới, cộng bảng 7.3). Trả `(mã, summaries)`."""
    runs, frames, orders, loads, where, _ = load_abba(path, rounds_wanted, configs)
    print(meta_text(check_meta(path, "abba", configs, rounds_wanted)) + "\n")
    rounds = list(range(rounds_wanted))
    heavy = [r for r in rounds if loaded(loads[r])]
    print(f"{len(rounds)} vòng đủ 6 lần chạy (2 A, 2 B, 2 A2); vòng nhiễm: hai lần cùng loại chênh > "
          f"{NOISE * 100:.0f} % (theo số đo) hoặc tải_ngoài >= {LOAD:.1f} lõi (loadavg thô chỉ báo cáo)")
    print(f"Vòng tải_ngoài >= {LOAD:.1f} (loại mọi số đo): {len(heavy)}/{len(rounds)}"
          + (f" ({', '.join(map(str, heavy))})" if heavy else ""))
    print()
    print_load_table(loads, rounds)
    for x, y, name in [("A", "B", "A (nhánh) / B (main)"), ("A", "A2", "A / A' (sàn nhiễu A/A)")]:
        for filtered in (False, True):
            title = "đã loại vòng nhiễm" if filtered else "chưa lọc"
            print(f"\n## {name}, {title}\n")
            print("| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |")
            print("|---|---:|---:|---:|---:|---:|---:|---:|")
            for key in KEYS:
                rws = compare(runs, loads, rounds, x, y, key)
                kept = [t for t in rws if not t[2]] if filtered else rws
                print(row(key, kept, len(rws) - len(kept) if filtered else 0))
    summaries = run_summaries(runs, loads, rounds)
    print("\n## Quy tắc 7.3 của lượt này (bảy số đo bị ràng buộc, chỉ vòng sạch)\n")
    print_rule_table(summaries)
    print("\n## Dòng `khung cuối` (mọi lần chạy)\n")
    for item in FRAMES:
        seen = {}
        for (r, label, n), f in sorted(frames.items()):
            seen.setdefault(f[item], set()).add(label)
        for text, labels in seen.items():
            print(f"- {item}: `{text}` ở {', '.join(sorted(labels))}")
    mismatches = counter_mismatches(path, frames, where)
    print("\n".join(machine_block([f"FRAME_COUNTERS_SAME={int(not mismatches)}"]
                                  + [f"FRAME_COUNTERS_AB {item}: A `{a}` / B `{b}`" for item, a, b in ab_differences(frames)]
                                  + [f"FRAME_COUNTERS_DIFF {m}" for m in mismatches])))
    if rows:
        print("\n## Số thô (ms) từng lần chạy\n")
        print("| vòng | thứ tự | tải_ngoài | loadavg | lần | " + " | ".join(KEYS) + " |")
        print("|---|---|---:|---:|---|" + "---:|" * len(KEYS))
        for r in rounds:
            order = orders[r][0]
            for label in LABELS:
                for n in (1, 2):
                    vals = runs[(r, label, n)]
                    cells = [num(vals[k], ".3f") for k in KEYS]
                    print(f"| {r} | {order} | {num(loads[r].external, '.3f')} | {num(loads[r].raw, '.2f')} | {label}{n} | "
                          + " | ".join(cells) + " |")
    if mismatches:
        for m in mismatches:
            print(f"FRAME_COUNTERS_DIFF {m}", file=sys.stderr)
        return 1, summaries
    return 0, summaries


def snapshot_keys(snaps):
    """Định danh lượt đo của một log (b9 fix6, mục 2 của QC pathb9-fix5): MỌI ảnh chụp, mỗi ảnh chụp cho hai khoá theo
    GIÁ TRỊ đã đọc (b9 fix5: không theo chữ, nên `1000.0` = `1000.00`, `010` = `10`): `("uptime", Fraction)` và
    `("cpu", 8 bộ đếm)`. Trả `{khoá: (vòng, start|done, dòng)}`. Hai lượt thật không chung khoá nào: uptime của một máy
    tăng theo thời gian và hai lượt không chạy chồng nhau; 8 bộ đếm `cpu` của cả máy (idle tăng liên tục) không lặp
    lại. Bốn cột `tree` (shell run.sh) không làm khoá riêng: ở đầu lượt chúng nhỏ và có thể trùng giữa hai lượt; trùng cả
    bộ ba thì đã trùng uptime."""
    keys = {}
    for r, pair in sorted(snaps.items()):
        for kind, snap in sorted(pair.items(), key=lambda item: item[1].line):
            for key in (("uptime", snap.uptime), ("cpu", tuple(snap.cpu))):
                keys.setdefault(key, (r, kind, snap.line))
    return keys


def distinct_runs(paths, path_mode=False, fix1=False):
    """Kết luận hai lượt cần HAI lượt đo khác nhau (b9 fix3, mục 3 của Codex pathb9-r3): từ chối hai đầu vào là cùng
    một tệp (`os.path.samefile`), có nội dung giống hệt (SHA-256) hay dùng chung BẤT KỲ ảnh chụp nào (`snapshot_keys`;
    b9 fix6: trước đó chỉ so ảnh chụp start đầu, nên sửa một trường của một ảnh chụp, hay ghép vòng của lượt này vào
    lượt kia, thành "hai lượt"). Sai ⇒ `DataError` [run.distinct]."""
    seen = []
    for path in paths:
        digest = hashlib.sha256(read_log(path)).hexdigest()
        snaps = parse_path(path, SCHEMA_FIX1 if fix1 else SCHEMA)[1] if path_mode else parse(path)[3]
        keys = snapshot_keys(snaps)
        for other, other_digest, other_keys in seen:
            shared = sorted(keys.keys() & other_keys.keys(), key=lambda k: keys[k][2])
            if os.path.samefile(path, other):
                why = "cùng một tệp"
            elif digest == other_digest:
                why = f"nội dung giống hệt (SHA-256 {digest[:12]}…)"
            elif shared:
                name, value = shared[0]
                (r, kind, line), (r2, kind2, line2) = keys[shared[0]], other_keys[shared[0]]
                shown = num(value, ".2f") if name == "uptime" else " ".join(map(str, value))
                why = (f"cùng lượt đo: dùng chung {len(shared)} giá trị ảnh chụp, đầu tiên {name} {shown} (vòng {r} "
                       f"{kind}, dòng {line}; ở {other}: vòng {r2} {kind2}, dòng {line2})")
            else:
                continue
            raise DataError(f"{path}:1: {other} và {path} là {why}: kết luận hai lượt cần hai lượt đo khác nhau "
                            f"[run.distinct]")
        seen.append((path, digest, keys))


def verdict_report(paths, rounds_wanted):
    """Báo cáo từng lượt rồi kết luận 7.3. Mã: lớn nhất của các lượt (2 lỗi dữ liệu, 1 bộ đếm lệch)."""
    codes, per_run = [], []
    # Kiểm dữ liệu của mọi lượt trước khi in bảng nào (lỗi ⇒ không in bảng, như một lượt). Kết luận hai lượt 7.3 là
    # của cấu hình `Off` (đăng ký b9), hai lượt cùng metadata (b9 fix5).
    distinct_runs(paths)
    configs = ("Off",)
    for path in paths:
        load_abba(path, rounds_wanted, configs)
    metas = [check_meta(path, "abba", configs, rounds_wanted) for path in paths]
    same_meta(paths, metas)
    for k, path in enumerate(paths, 1):
        print(f"# Lượt {k}: {path}\n")
        code, summaries = report(path, rounds_wanted, rows=False, configs=configs)
        codes.append(code)
        per_run.append(summaries)
        print()
    print(f"# Kết luận theo WP-MSAA 7.3 (hai lượt, {config_name(metas[0])})\n")
    print("| số đo | lượt 1: trung vị A/B % | lượt 1 đủ phân giải | lượt 2: trung vị A/B % | lượt 2 đủ phân giải "
          "| kết luận |")
    print("|---|---:|---|---:|---|---|")
    verdicts = []
    for key in BOUND:
        ss = [p[key] for p in per_run]
        v = verdict(ss)
        verdicts.append(v)
        cells = " | ".join(f"{fmt(s.med_ab)} | {'có' if resolved(s) else 'không'}" for s in ss)
        print(f"| {key} | {cells} | {v} |")
    print("\n".join(machine_block([f"VERDICT_KEY {key}={v}" for key, v in zip(BOUND, verdicts)]
                                  + [f"VERDICT={overall(verdicts)}"])))
    return max(codes)


def gauge_report(path, rounds_wanted):
    """Kiểm thước đo: mọi vòng nằm trong dải đăng ký theo số tiến trình bận. Mã 0 đạt, 1 không đạt."""
    runs, frames, orders, loads, where, spinners = load_and_check(path, rounds_wanted, "gauge", ("Off",))
    print(meta_text(check_meta(path, "gauge", ("Off",), rounds_wanted)) + "\n")
    rounds = list(range(rounds_wanted))
    for r in rounds:
        if r not in spinners:
            at = orders[r][1] if r in orders else where["eof"]
            raise DataError(f"{path}:{at}: vòng {r}: thiếu dòng spinners")
        if spinners[r][0] not in GAUGE_BANDS:
            raise DataError(f"{path}:{spinners[r][1]}: vòng {r}: số tiến trình bận {spinners[r][0]} ngoài "
                            f"{sorted(GAUGE_BANDS)}")
    print_load_table(loads, rounds, spinners)
    block = []
    bad = []
    for r in rounds:
        k = spinners[r][0]
        lo, hi = GAUGE_BANDS_Q[k]
        value = loads[r].external
        if (lo is not None and value < lo) or (value >= hi if k in GAUGE_OPEN_UPPER else value > hi):
            bad.append(f"vòng {r} (k = {k}): tải_ngoài {num(value, '.3f')} ngoài dải "
                       f"{'-∞' if lo is None else GAUGE_BANDS[k][0]}..{GAUGE_BANDS[k][1]}")
        if k == 2 and not loaded(loads[r]):
            bad.append(f"vòng {r} (k = 2): không bị loại (tải_ngoài {num(value, '.3f')} < {LOAD})")
    for k in sorted(GAUGE_BANDS):
        vals = [loads[r].external for r in rounds if spinners[r][0] == k]
        if not vals:
            bad.append(f"không có vòng nào với k = {k}")
        else:
            block.append(f"GAUGE_K{k} vòng={len(vals)} tải_ngoài={', '.join(num(v, '.3f') for v in vals)}")
    block += [f"GAUGE_BAD {b}" for b in bad] + [f"GAUGE={'PASS' if not bad else 'FAIL'}"]
    print("\n".join(machine_block(block)))
    return 0 if not bad else 1


# --- Lượt `Auto` duy nhất (đăng ký b9) ------------------------------------------------------------------------------


def verdict_one(s):
    """Kết luận một lượt cho một số đo (điều kiện 7.3 áp cho đúng một lượt), xét từ trên xuống."""
    if resolved(s) and s.med_ab > BUDGET_Q:
        return FAIL
    if enough_rounds(s) and s.med_ab > BUDGET_Q and s.med_ab > s.max_aa:
        return FAIL
    if resolved(s) and s.med_ab <= BUDGET_Q:
        return PASS
    return INSUFFICIENT


def verdict_one_report(path, rounds_wanted):
    """Báo cáo một lượt rồi kết luận một lượt (cấu hình `Auto`, đăng ký b9; tiêu đề theo metadata). Mã như `report`."""
    configs = ("Auto",)
    load_abba(path, rounds_wanted, configs)
    meta = check_meta(path, "abba", configs, rounds_wanted)
    code, summaries = report(path, rounds_wanted, rows=False, configs=configs)
    print(f"\n# Kết luận một lượt (lượt {config_name(meta)}, I-P1 về thời gian; đăng ký b9)\n")
    print("| số đo | trung vị A/B % | đủ phân giải | kết luận |")
    print("|---|---:|---|---|")
    verdicts = []
    for key in BOUND:
        s = summaries[key]
        v = verdict_one(s)
        verdicts.append(v)
        print(f"| {key} | {fmt(s.med_ab)} | {'có' if resolved(s) else 'không'} | {v} |")
    print("\n".join(machine_block([f"VERDICT_ONE_KEY {key}={v}" for key, v in zip(BOUND, verdicts)]
                                  + [f"VERDICT_ONE={overall(verdicts)}"])))
    return code


# --- Chế độ `path` (đăng ký b9; viết lại ở b9 fix1, bảng ràng buộc chéo ở b9 fix2) ---------------------------------
#
# Log của `MODE=path bash run.sh`: dòng `OTHERS_START=<n>` trước vòng đầu; mỗi vòng hai ảnh chụp như ABBA; giữa chúng
# `=== round <i> path frame_report` rồi đầu ra của `frame_report path --rounds 1 --first-round <i>` (dòng
# `PATHM <phần> k=v ...`, cuối là `PATHM done`), và `=== round <i> path probe` rồi đầu ra của bản test (dòng
# `PROBE <phần> k=v ...`, `PROBE end tess`, `PROBE end frame`); sau vòng cuối `OTHERS_END=<n>`. Đọc được cả log bench
# lẫn đầu ra đầy đủ của run.sh (dòng khác bị bỏ qua). Mỗi nhóm dòng có trạng thái kết thúc riêng (`PART_GROUPS`, b9 fix3):
# PATHM chỉ trước `PATHM done`; `tess`, `acount` chỉ trước `PROBE end tess`; `hitv`, `ip9`, `ip9sum` chỉ giữa `PROBE end
# tess` và `PROBE end frame`; dòng kết thúc đúng phần, đúng thứ tự, một lần [probe.order].
# Phần probe chỉ bắt đầu sau `PATHM done` của cùng vòng [part.order] (b9 fix9, #176).
#
# Ba loại kết quả của một ô ràng buộc, tách rõ (mã ô trong ngoặc vuông ở cuối mỗi thông báo, `CROSS_RULES`):
# - E, log sai: PARSE_ERROR, mã 2, không in kết luận. Gồm: thiếu vòng, phần, dòng kết thúc hay dòng của một khoá; trường
#   thiếu, thừa, lặp, sai kiểu hay ngoài miền (`SCHEMA`, kiểm chung cho MỌI trường); dòng lặp; và mọi ô E dưới.
# - D, số tất định lệch giữa các vòng: dòng `PATH_DETERMINISTIC_DIFF ... [ô]`, mã 1, khoá dựa trên số đó CHƯA ĐỦ DỮ LIỆU
#   (trừ khi khoá khác của hàng đã KHÔNG ĐẠT rõ). Giá trị lệch là dấu riêng `DIFF`, không bao giờ là `None` (`None` là
#   "không có số" hợp lệ, vd. V của H3; mục 5 của Codex pathb9-r2).
# - I, log đúng nhưng điều kiện dùng số không thoả: khoá CHƯA ĐỦ DỮ LIỆU, lý do mang mã ô ở dòng `PATH_KEY`, mã 0.
#
# Bảng ràng buộc chéo (b9 fix2). Mỗi loại dòng, mỗi trường: kiểu/miền (cột "kiểu", kiểm ở `SCHEMA`), quan hệ với trường
# khác cùng dòng, với dòng khác (cùng vòng; cùng ca qua các vòng; dòng khung với tóm tắt), với đăng ký 7.1. Hằng đăng ký:
# `PATH_ROUNDS` = 5 vòng, `PATH_FRAMES` = 60 khung, `HIT_PATHS`/`HIT_CLOSED` (H1 = 100 đa giác 64 đỉnh, H2 = một đa giác
# 10.000 đỉnh, H3 = một nét), `MISS_CASES`, `BURSTS` và `BURST_SCALES` (B3 scale 2), `TESS_CASES` (hậu tố `-s1`/`-s2` là
# scale), cận I-P9 = `FRAME_UNITS` + hai `min(u, U_PATH)` lớn nhất.
#
# | dòng | trường: kiểu | cùng dòng | dòng khác / qua vòng | đăng ký 7.1 |
# |---|---|---|---|---|
# | (lượt) | `OTHERS_START`, `OTHERS_END`: uint, mỗi dòng đúng một lần | — | START trước ảnh chụp đầu, END sau ảnh chụp cuối [run.others_lines] | cả hai = 0, không thì lượt không dùng [run.others_zero]; dòng `SKIPPED` trong một vòng là log sai [run.skipped]; `--path-verdict` chỉ với 5 vòng [run.registered_rounds]; hai đầu vào của kết luận hai lượt là hai lượt khác nhau (khác tệp, nội dung, ảnh chụp start đầu) [run.distinct]; dòng `KIT_META` ở đầu log, mode `path`, config `path`, b `-`, rounds = `--rounds`, hai lượt cùng metadata (b9 fix5, `META_RULES`, chung mọi chế độ) |
# | ảnh chụp | loadavg, uptime: real ≥ 0 / > 0; cpu 8 cột, tree 4 cột: uint; CLK_TCK = 100 [snap.clk] | Δcây ≤ Δbusy [snap.tree] | start trước done, không lồng vòng; uptime tăng, bộ đếm không giảm; không lùi giữa hai vòng [snap.order]; số CPU suy ra như nhau [snap.cpus] | `tải_ngoài` < 1,0 ⇒ vòng sạch |
# | `hit` | scene: enum base/H1..H3; round: uint; paths: uint; verts: uint hay `-`; frames: uint > 0; encode/upload/render_p50_ns: uint hay `-`; instance_bytes, bytes_uploaded, buffers, batches, passes, dropped: uint | — | round = vòng ngoài [fr.round]; thứ tự cảnh xoay theo vòng [fr.order]; Δinstance_bytes (cảnh − base) = 12V+4I+32P của `hitv` [hit.bytes, I]; Δinstance_bytes, paths, verts, Δbuffers giống mọi vòng [hit.det, D]; mẫu chỉ khi dropped = 0 ở cảnh và base | frames = 60 [fr.frames]; paths = `HIT_PATHS` [hit.paths]; verts = `HIT_CLOSED` (`-` ở H3) [hit.verts] |
# | `miss` | case: enum; kind: miss/hit; round, lines, segments, frames: uint; encode/render_p50_ns: uint hay `-`; errors, budget_errors, dropped, instance_bytes: uint | budget_errors ≤ errors ≤ frames [miss.errors]; dropped ≤ frames (một path mỗi khung) [miss.dropped]; segments = lines + 1 (move_to) [miss.segments] | round, thứ tự khối đảo theo vòng [fr.round, fr.order]; phân loại "từ chối"/"sạch" giống mọi vòng [miss.det, D]; segments = `segments` của probe `poly-miter-*-s1` (suy ra từ hai bảng, kiểm ở test) | frames = 60; lines = `MISS_CASES` [miss.lines] |
# | `reject` | scenario: B4; round, paths, frames: uint; encode/render_p50_ns: uint hay `-`; errors, budget_errors, dropped: uint | budget_errors ≤ errors ≤ frames [reject.errors]; dropped ≤ frames · paths [reject.dropped] | (paths, frames, errors, budget_errors, dropped) giống mọi vòng [reject.det, D] | paths = 10 [reject.paths]; frames = 60 |
# | `bframe` | scenario: B1..B3; scale: real > 0; burst, frame: uint; frame_ns, encode_ns, upload_ns: uint hay `-`; deferred, dropped, instance_bytes: uint; outcome: chữ (chỉ báo) | deferred ≤ paths, dropped ≤ paths [bframe.counts] | có `bsum` cùng (kịch bản, đợt) [bframe.burst]; khung 1..N liền, N = `frames` của `bsum`, khung N hết hoãn, khung trước còn hoãn [bframe.frames]; Σdeferred, Σdropped của đợt 1 giống mọi vòng [bframe.det, D] | scale = `BURST_SCALES` (B3 = 2) [bframe.scale] |
# | `bsum` | scenario: B1..B3; burst, paths, frames, app_requested: uint | — | burst ∈ {0, 1}; (frames, app_requested) đợt 1 giống mọi vòng [bsum.det, D] | paths = `BURSTS` [bsum.paths] |
# | `tess` | case: enum `TESS_CASES`; segments: uint > 0; scale, tol: real > 0; result: ok/err; verts, indices: uint hay `-`; reps, ns_max: uint > 0; ns_median: real > 0 (trung bình hai phần tử giữa khi số lần chẵn, b9 fix2); units: uint; u_full: uint hay `-` | ok ⇔ verts, indices là số, > 0, indices chia hết cho 3; err ⇔ cả hai `-` [tess.result]; ok ⇒ u_full = units ≤ `U_PATH`; err ⇒ units ≤ `U_PATH` và u_full `-` hay > `U_PATH` [tess.units]; reps 3..30 [tess.reps]; ns_max ≥ ns_median [tess.ns]; reps lẻ ⇒ ns_median nguyên, chẵn ⇒ bội 0,5 [tess.median]; reps khớp điều kiện dừng `TARGET_NS` của probe [tess.target] | (segments, scale, tol, result, verts, indices, units, u_full) giống mọi vòng [tess.det, D] | scale = hậu tố tên ca [tess.scale]; segments = `tess_segments(ca)` [tess.segments] |
# | `acount` ok | case: enum; steps, reps, ns_median > 0; activity, weight: uint; ns_per_step: real ≥ 0 | ns_per_step = ns_median/steps ± 0,006 [acount.ns_per_step]; reps 3..30 [acount.reps]; reps lẻ ⇒ ns_median nguyên, chẵn ⇒ bội 0,5 [acount.median]; reps không quá điều kiện dừng [acount.target] | (result, steps, activity) giống mọi vòng [acount.det, D] | weight = 170 [acount.weight] |
# | `acount` err | case; reason: chữ | — | như trên | khoá không có số ⇒ CHƯA ĐỦ |
# | `hitv` | scene: H1..H3; paths: uint > 0; verts, indices, hits, misses, culled, dropped, bytes, instance_bytes: uint; closed_verts: uint hay `-` | bytes = 12V+4I+32P [hitv.bytes]; indices chia hết cho 3, V = 0 ⇔ I = 0 [hitv.mesh]; hits = paths, misses = culled = dropped = 0 [hitv.cache, I]; closed_verts là số ⇒ = V [hitv.v_closed, I]; instance_bytes = bytes [hit.bytes, I] | cả dòng giống mọi vòng [hitv.det, D] | paths = `HIT_PATHS` [hitv.paths]; closed_verts = `HIT_CLOSED` [hitv.closed] |
# | `ip9` | scenario: B1..B4; frame: uint > 0; units, bound, deferred, misses, hits: uint; result: ok/budget | hits + misses ≤ paths, deferred ≤ misses [ip9.counts] | khung 1..N liền, N = `frames` của `ip9sum` ≤ 1.000, khung N hết hoãn, khung trước còn hoãn [ip9.frames]; bound = `bound` tóm tắt [ip9.bound_line]; chuỗi (units, deferred, misses, hits, result) giống mọi vòng [ip9.det, D] | result = ok, B4 ok hay budget [ip9.result] |
# | `ip9sum` | scenario; paths, frames: uint > 0; max_units, bound, over, sum_caps, cap1, cap2: uint | bound = 4.000.000 + cap1 + cap2 [ip9sum.bound]; cap2 ≤ cap1 ≤ `U_PATH`, cap1 + cap2 ≤ sum_caps ≤ cap1 + (paths − 1)·cap2 (một path: cap2 = 0, sum_caps = cap1) [ip9sum.caps] | max_units = max khung [ip9sum.max]; over = số khung units > bound, tính lại [ip9sum.over]; (frames, max_units, bound, over, sum_caps, cap1, cap2) giống mọi vòng [ip9sum.det, D] | paths = `BURSTS` [ip9sum.paths]; cận theo công thức I-P9 |
#
# Log của kit b9 fix1 (`--fix1-log`, chỉ để đọc lại `path-b9-pfix1`/`pfix2`): `ip9sum` không có cap1, cap2, nên
# [ip9sum.bound] kiểm khoảng suy ra được: `FRAME_UNITS + ⌈2·sum_caps/paths⌉ ≤ bound ≤ FRAME_UNITS + min(sum_caps,
# 2·U_PATH)` (tổng hai cap lớn nhất ≥ hai lần trung bình, ≤ Σcap, mỗi cap ≤ `U_PATH`), và [ip9sum.caps] chỉ còn
# `sum_caps ≤ paths · U_PATH`. Probe fix1 lấy phần tử giữa trên khi số lần lặp chẵn (mục 8) và không kiểm các lần lặp
# cùng kết quả (mục 4): parser không thấy được hai điều đó từ log.
#
# Mẫu của một khoá thời gian ở vòng r: chỉ khi r sạch (`tải_ngoài < LOAD`) và điều kiện hợp lệ của hàng ở vòng r thoả.
# Trạng thái khoá (`key_status`): < 3 mẫu ⇒ CHƯA ĐỦ DỮ LIỆU; trung vị > ngưỡng VÀ nhỏ nhất > ngưỡng ⇒ KHÔNG ĐẠT; trung vị
# ≤ ngưỡng ⇒ ĐẠT; còn lại CHƯA ĐỦ DỮ LIỆU. Hàng (`row_verdict`): có khoá KHÔNG ĐẠT ⇒ KHÔNG ĐẠT; mọi khoá bắt buộc ĐẠT ⇒
# ĐẠT; còn lại CHƯA ĐỦ DỮ LIỆU. Hai lượt: cùng ĐẠT ⇒ ĐẠT, cùng KHÔNG ĐẠT ⇒ KHÔNG ĐẠT, cùng BÁO SỐ ⇒ BÁO SỐ, còn lại CHƯA
# ĐỦ DỮ LIỆU. Khoá bắt buộc, mẫu tối thiểu, kết luận của từng hàng (không đổi từ b9 fix1):
#
# | hàng | (a) khoá bắt buộc | (b) mẫu hợp lệ tối thiểu | (c) điều kiện dùng số | (d) kết luận |
# |---|---|---|---|---|
# | `hit_cpu_per_vertex` | H1, H2, H3 (nền `base` là mốc) | 3 vòng sạch mỗi cảnh | mọi ô của `hit`, `hitv` không D/I; mẫu: `encode_p50_ns` của cảnh và nền là số, `dropped` = 0 ở cả hai | quy tắc khoá, ngưỡng 100 ns/đỉnh |
# | `miss_stroke_per_segment` | stroke1k, stroke10k; stroke100k: N/A nếu bị từ chối (dự kiến, D-2), không thì như khoá khác | 3 vòng sạch cho Δencode; 3 cho probe khi xét KHÔNG ĐẠT | mỗi vòng: ca "từ chối" = cả hai khối có `errors` = `budget_errors` = `frames` và `dropped` = `frames`; ca "sạch" = cả hai khối `errors` = `dropped` = 0, p50 là số; còn lại ⇒ vòng đó không có mẫu. Từ chối ở mọi vòng nhưng không dự kiến ⇒ CHƯA ĐỦ; ở một số vòng ⇒ [miss.det]. Probe: `tess` của `poly-miter-*-s1`, `result=ok`, và ca probe không lệch giữa các vòng [tess.det] (b9 fix3: lệch ⇒ khoá `:probe` CHƯA ĐỦ, không xác nhận gì) | KHÔNG ĐẠT chỉ khi CÙNG một ca có Δencode KHÔNG ĐẠT và probe KHÔNG ĐẠT; ĐẠT khi mọi khoá không N/A có Δencode ĐẠT; ngưỡng 2.000 ns/đoạn |
# | `ns_le_u` | 30 ca `TESS_CASES` | 3 vòng sạch mỗi ca | không [tess.det]; `units` > 0 (không thì không có tỉ số ⇒ CHƯA ĐỦ) | quy tắc khoá trên ns/u, ngưỡng 1 |
# | `acount` | 13 ca `ACOUNT_CASES` | 3 vòng sạch có `result=ok` mỗi ca | không [acount.det]; mẫu = `ns_median/steps` | quy tắc khoá, ngưỡng 170 ns/bước |
# | `ip9` | B1, B2, B3, B4, mọi vòng | mọi vòng (tất định) | không [ip9sum.det], [ip9.det] | KHÔNG ĐẠT nếu một kịch bản tất định có over > 0; ĐẠT nếu cả bốn tất định và over = 0 |
# | `ip11_frames` | B1, B2, B3, đợt 1, mọi vòng | mọi vòng (tất định) | không [bsum.det], [bframe.det] | KHÔNG ĐẠT nếu một kịch bản tất định có frames > P hay app_requested ≠ 0; ĐẠT nếu cả ba tất định và thoả |
# | `create_buffer_init` (báo số, không ngưỡng) | Δ`upload_ns` H1..H3 so nền; `upload_ns` lớn nhất đợt 1 của B1..B3 | 3 vòng sạch mỗi khoá | như mẫu của `hit` với `upload_p50_ns`; đợt 1 có ít nhất một `upload_ns` là số | BÁO SỐ nếu mọi khoá đủ mẫu, không thì CHƯA ĐỦ DỮ LIỆU; không bao giờ ĐẠT/KHÔNG ĐẠT |
#
# `reject` (B4 ở offscreen, báo số): bảng in "mọi path bị bỏ ở mọi khung, chỉ lỗi Budget" (có/KHÔNG).

HIT_LIMIT_NS = 100.0  # 0,1 µs/đỉnh (mục 7, "Khung có path, cache trúng")
MISS_LIMIT_NS = 2000.0  # 2 µs/đoạn (mục 7, "Tessellation khi trượt cache", nét Butt/Miter polyline, chốt)
RATIO_LIMIT = 1.0  # ns ≤ u (D-4)
ACTIVITY_COUNT = 170  # ns/bước, `weights::ACTIVITY_COUNT` (b2); không nới
MIN_CLEAN_PATH = 3
FRAME_UNITS = 4_000_000  # `FRAME_TESSELLATION_UNITS`
U_PATH = 16_000_000  # `graphics::path::U_PATH` (trần công một path)
PATH_FRAMES = 60  # `frame_report path --frames 60` (7.1)
PATH_ROUNDS = 5  # `MODE=path`: 5 vòng (7.1)
IP9_MAX_FRAMES = 1_000  # probe_frame.rs `IP9_MAX_FRAMES`
TESS_REPS = (3, 30)  # probe_tess.rs `MIN_REPS`, `MAX_REPS`
TARGET_NS = 200_000_000  # probe_tess.rs `TARGET_NS`: lặp tới khi tổng ≥ 0,2 s (hay đủ `MAX_REPS` lần)
HIT_SCENES = ["H1", "H2", "H3"]
HIT_ALL = ["base"] + HIT_SCENES
# 7.1: H1 = nền + 100 đa giác lồi 64 đỉnh (V = 6.400), H2 = nền + một đa giác 10.000 đỉnh, H3 = nền + một nét (V không có
# dạng đóng: `-`). `HIT_CLOSED` là V dạng đóng mà ví dụ in ở `hit` và probe in ở `closed_verts`.
HIT_PATHS = {"base": 0, "H1": 100, "H2": 1, "H3": 1}
HIT_CLOSED = {"base": 0, "H1": 6_400, "H2": 10_000, "H3": None}
MISS_CASES = {"stroke1k": 1_000, "stroke10k": 10_000, "stroke100k": 99_999}
MISS_PROBE = {"stroke1k": "poly-miter-1k-s1", "stroke10k": "poly-miter-10k-s1", "stroke100k": "poly-miter-100k-s1"}
MISS_EXPECTED_REJECT = {"stroke100k"}  # 7.1: 99.999 đoạn dự kiến `U_PATH` từ chối (D-2) ⇒ "không áp dụng"
BURSTS = {"B1": 100, "B2": 100, "B3": 100, "B4": 10}
BURST_SCALES = {"B1": 1.0, "B2": 1.0, "B3": 2.0, "B4": 1.0}  # 7.1: B3 ở scale 2; còn lại theo `path_fixtures::BURSTS`
HEADLESS_BURSTS = ["B1", "B2", "B3"]  # B4: path bị trần từ chối ⇒ khung `Err(Budget)`, headless dừng; đo ở `reject`
REJECT = "B4"
BURST_IDS = [0, 1]  # 1 đợt khởi động + 1 đợt đo (`--rounds 1`)
STYLES = ["fill", "miter", "round"]
TESS_CASES = ([f"poly-{k}-{n}-s{s}" for s in (1, 2) for n in ("1k", "10k", "100k") for k in STYLES]
              + [f"bez-{k}-{n}-s{s}" for s in (1, 2) for n in ("1k", "10k") for k in STYLES])
ACOUNT_CASES = [c for c in TESS_CASES if "-fill-" in c] + [f"ring-{n}-s1" for n in (1000, 10000, 99999)]
PATH_HEAD = re.compile(r"^=== round ([0-9]+) path (frame_report|probe)\s*$")
KV = re.compile(r"^(PATHM|PROBE) (\w+)((?: \S+=\S*)+)\s*$")
END_LINE = re.compile(r"^(PATHM|PROBE) (done|end tess|end frame)\s*$")
OTHERS_LINE = re.compile(r"^OTHERS_(START|END)=(.*?)\s*$")
PATH_ROWS = ["hit_cpu_per_vertex", "miss_stroke_per_segment", "ns_le_u", "acount", "ip9", "ip11_frames",
             "create_buffer_init"]
REPORT = "BÁO SỐ"
NA = "không áp dụng"

# Ô của bảng ràng buộc chéo: mã → (loại, nội dung). Loại E = log sai, D = lệch tất định, I = không dùng số, V = điều kiện
# của `--path-verdict`. Mỗi ô có đúng một đột biến trong test (`CROSS_MUTATIONS` của test_parse.py).
CROSS_RULES = {
    "run.others_lines": ("E", "đúng một OTHERS_START trước vòng đầu và một OTHERS_END sau vòng cuối, giá trị uint"),
    "run.others_zero": ("E", "OTHERS_START = OTHERS_END = 0 (7.1 Máy), không thì lượt không dùng"),
    "run.skipped": ("E", "không dòng SKIPPED nào trong một vòng (không adapter là không đo)"),
    "part.order": ("E", "mỗi vòng: phần frame_report, `PATHM done`, rồi mới tới phần probe (thứ tự của run.sh, #176)"),
    "probe.order": ("E", "dòng dữ liệu trong đúng nhóm: PATHM trước `PATHM done`; tess, acount trước `PROBE end tess`; "
                         "hitv, ip9, ip9sum sau `PROBE end tess`, trước `PROBE end frame`; dòng kết thúc đúng phần, đúng "
                         "thứ tự, một lần"),
    "run.registered_rounds": ("V", "kết luận hai lượt chỉ với 5 vòng đăng ký"),
    "run.distinct": ("V", "kết luận hai lượt cần hai lượt đo khác nhau: khác tệp, khác nội dung, khác ảnh chụp start đầu"),
    "snap.clk": ("E", "CLK_TCK = 100 (USER_HZ của Linux)"),
    "snap.tree": ("E", "Δcây bench ≤ Δbusy mỗi vòng"),
    "snap.order": ("E", "uptime và bộ đếm không lùi giữa hai vòng liền nhau"),
    "snap.cpus": ("E", "số CPU suy ra Σ tick / (Δt · CLK_TCK) gần một số nguyên ≥ 1, như nhau ở mọi vòng"),
    "fr.round": ("E", "trường round của hit/miss/reject = vòng ngoài"),
    "fr.order": ("E", "thứ tự cảnh hit xoay, thứ tự khối miss/hit đảo theo vòng"),
    "fr.frames": ("E", "frames của hit/miss/reject = 60"),
    "hit.paths": ("E", "paths của hit = số path đăng ký của cảnh"),
    "hit.verts": ("E", "verts của hit = V dạng đóng đăng ký (`-` ở H3)"),
    "hit.bytes": ("I", "Δinstance_bytes của ví dụ = 12V+4I+32P = instance_bytes của probe"),
    "hit.det": ("D", "Δinstance_bytes, paths, verts, Δbuffers của hit giống mọi vòng"),
    "hitv.paths": ("E", "paths của hitv = số path đăng ký của cảnh"),
    "hitv.closed": ("E", "closed_verts của hitv = V dạng đóng đăng ký"),
    "hitv.bytes": ("E", "bytes của hitv = 12V+4I+32P"),
    "hitv.mesh": ("E", "indices của hitv chia hết cho 3; V = 0 ⇔ I = 0"),
    "hitv.cache": ("I", "khung trúng: hits = paths, misses = culled = dropped = 0"),
    "hitv.v_closed": ("I", "V của probe = V dạng đóng (khi có)"),
    "hitv.det": ("D", "dòng hitv giống mọi vòng"),
    "miss.lines": ("E", "lines = số đoạn đăng ký của ca"),
    "miss.segments": ("E", "segments = lines + 1"),
    "miss.errors": ("E", "budget_errors ≤ errors ≤ frames"),
    "miss.dropped": ("E", "dropped ≤ frames"),
    "miss.det": ("D", "phân loại từ chối/sạch giống mọi vòng"),
    "reject.paths": ("E", "paths của reject = 10"),
    "reject.errors": ("E", "budget_errors ≤ errors ≤ frames"),
    "reject.dropped": ("E", "dropped ≤ frames · paths"),
    "reject.det": ("D", "số của reject giống mọi vòng"),
    "bframe.scale": ("E", "scale của bframe = scale đăng ký của kịch bản (B3 = 2)"),
    "bframe.burst": ("E", "mỗi bframe có bsum cùng (kịch bản, đợt), đợt ∈ {0, 1}"),
    "bframe.frames": ("E", "khung 1..N liền, N = frames của bsum, khung N hết hoãn, khung trước còn hoãn"),
    "bframe.counts": ("E", "deferred ≤ paths, dropped ≤ paths"),
    "bframe.det": ("D", "Σdeferred, Σdropped của đợt 1 giống mọi vòng"),
    "bsum.paths": ("E", "paths của bsum = số path đăng ký"),
    "bsum.det": ("D", "(frames, app_requested) đợt 1 giống mọi vòng"),
    "tess.scale": ("E", "scale = hậu tố -s1/-s2 của tên ca"),
    "tess.segments": ("E", "segments = số đoạn của ca (tô n + 4, nét n + 1, tổng ≤ 100.000)"),
    "tess.result": ("E", "ok ⇔ verts, indices là số > 0, indices chia hết cho 3; err ⇔ cả hai `-`"),
    "tess.units": ("E", "ok ⇒ u_full = units ≤ U_PATH; err ⇒ units ≤ U_PATH, u_full `-` hay > U_PATH"),
    "tess.reps": ("E", "reps 3..30"),
    "tess.ns": ("E", "ns_max ≥ ns_median"),
    "tess.median": ("E", "reps lẻ ⇒ ns_median nguyên; reps chẵn ⇒ 2·ns_median nguyên (trung vị probe, b9 fix3)"),
    "tess.det": ("D", "(segments, scale, tol, result, verts, indices, units, u_full) giống mọi vòng"),
    "acount.weight": ("E", "weight = 170"),
    "tess.target": ("E", "reps khớp điều kiện dừng của probe (tổng ≥ TARGET_NS hay đủ 30 lần): reps < 30 ⇒ tổng lớn nhất có "
                         "thể từ ns_median, ns_max ≥ TARGET_NS; reps > 3 ⇒ tổng nhỏ nhất của reps − 1 lần đầu < TARGET_NS"),
    "acount.reps": ("E", "reps 3..30"),
    "acount.target": ("E", "như [tess.target], chỉ chiều reps > 3 (dòng acount không có ns_max)"),
    "acount.median": ("E", "reps lẻ ⇒ ns_median nguyên; reps chẵn ⇒ 2·ns_median nguyên (trung vị probe, b9 fix3)"),
    "acount.ns_per_step": ("E", "ns_per_step = ns_median/steps ± 0,006"),
    "acount.det": ("D", "(result, steps, activity) giống mọi vòng"),
    "ip9.frames": ("E", "khung 1..N liền, N = frames tóm tắt ≤ 1.000, khung N hết hoãn, khung trước còn hoãn"),
    "ip9.bound_line": ("E", "bound mỗi khung = bound tóm tắt"),
    "ip9.result": ("E", "result = ok (B4: ok hay budget)"),
    "ip9.counts": ("E", "hits + misses ≤ paths, deferred ≤ misses"),
    "ip9.det": ("D", "chuỗi khung (units, deferred, misses, hits, result) giống mọi vòng"),
    "ip9sum.paths": ("E", "paths = số path đăng ký"),
    "ip9sum.max": ("E", "max_units = max units của khung"),
    "ip9sum.over": ("E", "over = số khung units > bound, tính lại"),
    "ip9sum.bound": ("E", "bound = 4.000.000 + cap1 + cap2 (log fix1: trong khoảng suy từ sum_caps)"),
    "ip9sum.caps": ("E", "cap2 ≤ cap1 ≤ U_PATH, cap1 + cap2 ≤ sum_caps ≤ cap1 + (paths − 1)·cap2"),
    "ip9sum.det": ("D", "(frames, max_units, bound, over, sum_caps, cap1, cap2) giống mọi vòng"),
}


def tess_segments(case):
    """Số đoạn (`Path::segment_count`, `move_to` tính một đoạn) của ca `tess` theo 7.1: n = 1.000 / 10.000 / 100.000;
    vùng tô `n + 4` với n ≤ 99.996, nét `n + 1` với n ≤ 99.999 (tổng ≤ `MAX_PATH_SEGMENTS` = 100.000)."""
    _, kind, size, _ = case.split("-")
    n = {"1k": 1_000, "10k": 10_000, "100k": 100_000}[size]
    return min(n, 99_996) + 4 if kind == "fill" else min(n, 99_999) + 1


def tess_scale(case):
    """Scale theo hậu tố tên ca (`-s1`, `-s2`)."""
    return Fraction(case.rsplit("-s", 1)[1])


def _uint(text):
    if not re.fullmatch(r"[0-9]+", text):
        raise ValueError("cần số nguyên không âm")
    return int(text)


def _pint(text):
    v = _uint(text)
    if v == 0:
        raise ValueError("cần số nguyên dương")
    return v


def _uint_or_dash(text):
    return None if text == "-" else _uint(text)


def _real(text, positive=False):
    v = decimal_value(text)
    if positive and v == 0:
        raise ValueError("cần số dương")
    return v


def _preal(text):
    return _real(text, positive=True)


def _text(text):
    if not text:
        raise ValueError("rỗng")
    return text


def _enum(values):
    allowed = [str(v) for v in values]

    def check(text):
        if text not in allowed:
            raise ValueError(f"ngoài {allowed}")
        return text
    return check


# Trường của mỗi loại dòng: đúng tập này (thiếu, thừa hay lặp ⇒ log sai), mỗi trường qua hàm kiểu/miền.
SCHEMA = {
    ("PATHM", "hit"): {"scene": _enum(HIT_ALL), "round": _uint, "paths": _uint, "verts": _uint_or_dash,
                       "frames": _pint, "encode_p50_ns": _uint_or_dash, "upload_p50_ns": _uint_or_dash,
                       "render_p50_ns": _uint_or_dash, "instance_bytes": _uint, "bytes_uploaded": _uint,
                       "buffers": _uint, "batches": _uint, "passes": _uint, "dropped": _uint},
    ("PATHM", "miss"): {"case": _enum(MISS_CASES), "kind": _enum(["miss", "hit"]), "round": _uint, "lines": _pint,
                        "segments": _pint, "frames": _pint, "encode_p50_ns": _uint_or_dash,
                        "render_p50_ns": _uint_or_dash, "errors": _uint, "budget_errors": _uint, "dropped": _uint,
                        "instance_bytes": _uint},
    ("PATHM", "reject"): {"scenario": _enum([REJECT]), "round": _uint, "paths": _pint, "frames": _pint,
                          "encode_p50_ns": _uint_or_dash, "render_p50_ns": _uint_or_dash, "errors": _uint,
                          "budget_errors": _uint, "dropped": _uint},
    ("PATHM", "bframe"): {"scenario": _enum(HEADLESS_BURSTS), "scale": _preal, "burst": _uint, "frame": _pint,
                          "frame_ns": _uint_or_dash, "encode_ns": _uint_or_dash, "upload_ns": _uint_or_dash,
                          "deferred": _uint, "dropped": _uint, "instance_bytes": _uint, "outcome": _text},
    ("PATHM", "bsum"): {"scenario": _enum(HEADLESS_BURSTS), "burst": _uint, "paths": _pint, "frames": _pint,
                        "app_requested": _uint},
    ("PROBE", "tess"): {"case": _enum(TESS_CASES), "segments": _pint, "scale": _preal, "tol": _preal,
                        "result": _enum(["ok", "err"]), "verts": _uint_or_dash, "indices": _uint_or_dash,
                        "reps": _pint, "ns_median": _preal, "ns_max": _pint, "units": _uint, "u_full": _uint_or_dash},
    ("PROBE", "acount", "ok"): {"case": _enum(ACOUNT_CASES), "result": _enum(["ok"]), "steps": _pint,
                                "activity": _uint, "reps": _pint, "ns_median": _preal, "ns_per_step": _real,
                                "weight": _uint},
    ("PROBE", "acount", "err"): {"case": _enum(ACOUNT_CASES), "result": _enum(["err"]), "reason": _text},
    ("PROBE", "hitv"): {"scene": _enum(HIT_SCENES), "paths": _pint, "verts": _uint, "indices": _uint, "hits": _uint,
                        "misses": _uint, "culled": _uint, "dropped": _uint, "bytes": _uint,
                        "instance_bytes": _uint, "closed_verts": _uint_or_dash},
    ("PROBE", "ip9"): {"scenario": _enum(BURSTS), "frame": _pint, "units": _uint, "bound": _uint,
                       "deferred": _uint, "misses": _uint, "hits": _uint, "result": _enum(["ok", "budget"])},
    ("PROBE", "ip9sum"): {"scenario": _enum(BURSTS), "paths": _pint, "frames": _pint, "max_units": _uint,
                          "bound": _uint, "over": _uint, "sum_caps": _uint, "cap1": _uint, "cap2": _uint},
}
# Dạng log của kit b9 fix1 (chỉ `--fix1-log`): `ip9sum` chưa có hai cap.
SCHEMA_FIX1 = dict(SCHEMA)
SCHEMA_FIX1[("PROBE", "ip9sum")] = {k: v for k, v in SCHEMA[("PROBE", "ip9sum")].items() if k not in ("cap1", "cap2")}


def new_round():
    return {"parts": {}, "flags": {}, "stage": {}, "hit": [], "miss": [], "reject": [], "bframe": [], "bsum": [],
            "tess": {}, "acount": {}, "hitv": {}, "ip9": [], "ip9sum": {}}


# Nhóm dòng của mỗi phần, theo thứ tự in (b9 fix3, mục 4 của Codex pathb9-r3): `(các loại dòng, dòng kết thúc)`. Bản test
# chạy `perf_probe_tess` rồi `perf_probe_frame` (libtest xếp theo tên, `--test-threads=1`), nên nhóm `tess` kết thúc
# trước khi nhóm `frame` bắt đầu. Mỗi nhóm có trạng thái kết thúc riêng: dòng dữ liệu chỉ hợp lệ khi nhóm của nó đang mở.
PART_GROUPS = {
    "frame_report": [({"hit", "miss", "reject", "bframe", "bsum"}, "done")],
    "probe": [({"tess", "acount"}, "end_tess"), ({"hitv", "ip9", "ip9sum"}, "end_frame")],
}


def parse_fields(path, n, source, section, text, schemas=SCHEMA):
    """Trường của một dòng `PATHM|PROBE <phần> k=v ...` theo `schemas`: dict trường → giá trị đã đổi kiểu."""
    def fail(reason):
        raise DataError(f"{path}:{n}: {source} {section}: {reason}")
    raw = {}
    for item in text.split():
        k, eq, v = item.partition("=")
        if not eq or not k:
            fail(f"mục sai dạng {item!r}")
        if k in raw:
            fail(f"trường {k} lặp lại")
        raw[k] = v
    key = (source, section)
    if key == ("PROBE", "acount"):
        key = (source, section, raw.get("result"))
    if key not in schemas:
        if source == "PROBE" and section == "acount":
            fail(f"result phải là ok hay err: {raw.get('result')!r}")
        if (source, section) not in {k[:2] for k in schemas}:
            raise DataError(f"{path}:{n}: phần lạ: {section}")
        fail("dòng sai chỗ")
    schema = schemas[key]
    missing = [k for k in schema if k not in raw]
    if missing:
        fail(f"thiếu trường {', '.join(missing)}")
    extra = [k for k in raw if k not in schema]
    if extra:
        fail(f"trường lạ {', '.join(extra)}")
    out = {}
    for k, check in schema.items():
        try:
            out[k] = check(raw[k])
        except ValueError as e:
            fail(f"trường {k}={raw[k]!r}: {e}")
    return out


def machine_check(path, snaps):
    """7.1 "Máy" (mục 6 của Codex pathb9-r2), chung cho mọi chế độ: log có đúng một dòng `OTHERS_START=<n>` trước ảnh
    chụp đầu tiên và đúng một `OTHERS_END=<n>` sau ảnh chụp cuối cùng, cả hai bằng 0. run.sh ghi hai dòng này vào log
    bench (b9 fix2); log bench tách từ lượt cũ không có chúng: đọc đầu ra đầy đủ của run.sh của lượt đó, nơi hai dòng
    đã in. Sai ⇒ `DataError` (lượt không dùng)."""
    found = {"START": [], "END": []}
    with read_text(path) as f:
        for n, line in enumerate(f, 1):
            m = OTHERS_LINE.match(line)
            if m:
                found[m.group(1)].append((n, m.group(2)))
    lines = [s.line for r in snaps.values() for s in r.values()]
    first, last = (min(lines), max(lines)) if lines else (0, 0)
    values = {}
    for kind in ("START", "END"):
        rows = found[kind]
        if not rows:
            raise DataError(f"{path}:1: thiếu dòng OTHERS_{kind}=<n> (7.1 Máy; log bench tách từ lượt trước b9 fix2 "
                            f"không có dòng này: đọc đầu ra đầy đủ của run.sh) [run.others_lines]")
        if len(rows) > 1:
            raise DataError(f"{path}:{rows[1][0]}: dòng OTHERS_{kind} lặp lại (dòng {rows[0][0]}) [run.others_lines]")
        n, text = rows[0]
        if not re.fullmatch(r"[0-9]+", text):
            raise DataError(f"{path}:{n}: OTHERS_{kind}={text!r} không phải số nguyên không âm [run.others_lines]")
        if kind == "START" and lines and n > first:
            raise DataError(f"{path}:{n}: OTHERS_START phải đứng trước vòng đầu (ảnh chụp dòng {first}) "
                            f"[run.others_lines]")
        if kind == "END" and lines and n < last:
            raise DataError(f"{path}:{n}: OTHERS_END phải đứng sau vòng cuối (ảnh chụp dòng {last}) [run.others_lines]")
        values[kind] = (int(text), n)
    if values["START"][0] or values["END"][0]:
        raise DataError(f"{path}:{values['START'][1]}: OTHERS_START={values['START'][0]} OTHERS_END="
                        f"{values['END'][0]}: có tiến trình cargo/rustc/bench khác ở đầu hay cuối lượt ⇒ lượt không "
                        f"dùng (7.1 Máy), chạy lại [run.others_zero]")


def parse_path(path, schemas=SCHEMA):
    """Đọc log `path`. Trả `(rounds, snaps, clk, eof)`: `rounds[vòng]` như `new_round()`; các phần có thứ tự là list
    `(dòng, trường)`, các phần theo khoá là dict khoá → `(dòng, trường)`."""
    rounds, snaps, clk = {}, {}, None
    open_round, part = None, None
    n = 0

    def fail(n, reason):
        raise DataError(f"{path}:{n}: {reason}")

    with read_text(path) as f:
        for n, line in enumerate(f, 1):
            if line.startswith("RUN_FAILED") or line.startswith("RUN_TIMEOUT"):
                fail(n, f"lần chạy lỗi: {line.strip()}")
            if line.startswith("SKIPPED") and open_round is not None:
                fail(n, f"vòng {open_round}: {line.strip()} (không adapter: không phải số đo) [run.skipped]")
            m = CLK_LINE.match(line)
            if m:
                if clk is not None or snaps:
                    fail(n, "dòng CLK_TCK lặp lại hay đứng sau vòng đầu")
                value = int(m.group(1))
                if value <= 0:
                    fail(n, f"CLK_TCK phải dương: {value}")
                clk = (value, n)
                continue
            if SNAP_PREFIX.match(line):
                m = SNAP_LINE.match(line)
                if not m:
                    fail(n, f"dòng ảnh chụp sai dạng: {line.strip()}")
                r, kind = int(m.group(1)), m.group(2)
                seen = snaps.setdefault(r, {})
                if kind in seen or (kind == "done" and "start" not in seen):
                    fail(n, f"vòng {r}: dòng {kind} lặp lại hay sai thứ tự")
                if kind == "start" and open_round is not None:
                    fail(n, f"vòng {r} bắt đầu khi vòng {open_round} chưa có dòng done")
                try:
                    load, up = _real(m.group(3)), _preal(m.group(4))
                except ValueError as e:
                    fail(n, f"vòng {r}: loadavg/uptime sai: {e}")
                seen[kind] = Snap(load, up, [int(x) for x in m.group(5).split()],
                                  [int(m.group(k)) for k in range(6, 10)], n)
                open_round = r if kind == "start" else None
                part = None
                continue
            m = PATH_HEAD.match(line)
            if m:
                r = int(m.group(1))
                if open_round != r:
                    fail(n, f"phần của vòng {r} nằm ngoài khối của vòng đó")
                part = m.group(2)
                data = rounds.setdefault(r, new_round())
                if part in data["parts"]:
                    fail(n, f"vòng {r}: phần {part} lặp lại")
                if part == "probe" and "done" not in data["flags"]:
                    fail(n, f"vòng {r}: phần probe bắt đầu khi phần frame_report chưa có dòng `PATHM done` (run.sh chạy "
                            f"frame_report xong rồi mới chạy probe) [part.order]")
                data["parts"][part] = n
                continue
            m = END_LINE.match(line) or KV.match(line)
            if not m:
                if line.startswith("PATHM") or line.startswith("PROBE"):
                    fail(n, f"dòng sai dạng: {line.strip()}")
                continue
            if part is None:
                fail(n, f"dòng {m.group(1)} ngoài phần nào: {line.strip()}")
            want = "PATHM" if part == "frame_report" else "PROBE"
            if m.group(1) != want:
                fail(n, f"dòng {m.group(1)} trong phần {part}")
            data = rounds[open_round]
            groups = PART_GROUPS[part]
            stage = data["stage"].get(part, 0)
            if m.re is END_LINE:
                flag = m.group(2).replace(" ", "_")
                if stage >= len(groups) or flag != groups[stage][1]:
                    want_end = "hết (đã đủ dòng kết thúc)" if stage >= len(groups) else groups[stage][1]
                    fail(n, f"vòng {open_round}: dòng kết thúc `{line.strip()}` sai chỗ trong phần {part} (cần "
                            f"{want_end}; lặp lại, sai thứ tự hay của phần khác) [probe.order]")
                data["flags"][flag] = n
                data["stage"][part] = stage + 1
                continue
            section = m.group(2)
            fields = parse_fields(path, n, m.group(1), section, m.group(3), schemas)
            home = next(k for k, (sections, _) in enumerate(groups) if section in sections)
            if home != stage:
                if home < stage:
                    where_ = f"sau dòng kết thúc `{groups[home][1]}` của nhóm nó"
                else:
                    where_ = f"trước dòng kết thúc `{groups[stage][1]}` của nhóm trước"
                fail(n, f"vòng {open_round}: dòng {m.group(1)} {section} {where_} (phần {part}) [probe.order]")
            table = data.get(section)
            if section in ("hit", "miss", "reject", "bframe", "bsum", "ip9"):
                table.append((n, fields))
                continue
            key = {"tess": "case", "acount": "case", "hitv": "scene", "ip9sum": "scenario"}[section]
            if fields[key] in table:
                fail(n, f"vòng {open_round}: {section} {fields[key]} lặp lại (dòng {table[fields[key]][0]})")
            table[fields[key]] = (n, fields)
    return rounds, snaps, clk, n


def median_fits_reps(f):
    """Trung vị probe (b9 fix2: phần tử giữa khi số lần lẻ, trung bình hai phần tử giữa khi chẵn, trên thời gian ns
    nguyên): reps lẻ ⇒ ns_median nguyên; reps chẵn ⇒ 2·ns_median nguyên (b9 fix3, mục 8 của Codex pathb9-r3)."""
    m = Fraction(f["ns_median"])
    return (m.denominator == 1) if f["reps"] % 2 else ((2 * m).denominator == 1)


def stop_rule_problem(reps, median, ns_max=None):
    """Số lần lặp có thể là chỗ dừng của probe không (`repeat` của probe_tess.rs: ít nhất 3 lần, dừng khi tổng ≥
    `TARGET_NS` hay đủ 30 lần; b9 fix9, #176). Chỉ biết trung vị và lần chậm nhất, nên xét cận của tổng:
    - reps < 30 ⇒ đã đạt đích: ⌊reps/2⌋ + 1 lần ≤ trung vị (reps chẵn: hai phần tử giữa có tổng 2 · trung vị), các lần còn
      lại ≤ ns_max; cận trên này (≤ reps · ns_max) phải ≥ `TARGET_NS`;
    - reps > 3 ⇒ reps − 1 lần đầu chưa đạt đích: ít nhất ⌊(reps − 1)/2⌋ trong số đó ≥ trung vị (đúng cả với trung vị "phần tử
      giữa trên" của probe fix1).
    Trả lý do, hay None."""
    if ns_max is not None and reps < TESS_REPS[1]:
        most = (reps // 2 + 1) * median + ((reps - 1) // 2) * ns_max
        if most < TARGET_NS:
            return f"dừng ở lần {reps} nhưng tổng nhiều nhất {num(most, '.1f')} ns < {TARGET_NS}"
    if reps > TESS_REPS[0]:
        least = ((reps - 1) // 2) * median
        if least >= TARGET_NS:
            return f"lặp tới lần {reps} dù {reps - 1} lần đầu đã ≥ {num(least, '.1f')} ns ≥ {TARGET_NS}"
    return None


def _frames_of(path, rows, label, want_frames, rule, max_frames=None):
    """Dòng khung (`bframe` hay `ip9`) của một chuỗi: khung 1..N liền, không trùng, theo thứ tự log; N = `want_frames`;
    khung N `deferred` = 0, khung trước > 0. Sai ⇒ `DataError` mang mã ô `rule`. Trả danh sách trường."""
    tag = f" [{rule}]"
    if not rows:
        raise DataError(f"{path}:{want_frames[1]}: {label}: không có dòng khung nào (tóm tắt khai {want_frames[0]})"
                        + tag)
    frames = [f for _, f in rows]
    numbers = [f["frame"] for f in frames]
    n_sum, at = want_frames
    if numbers != list(range(1, len(numbers) + 1)):
        raise DataError(f"{path}:{rows[0][0]}: {label}: khung phải là 1..N liền, không trùng, theo thứ tự; có {numbers[:12]}"
                        + (" ..." if len(numbers) > 12 else "") + tag)
    if len(numbers) != n_sum:
        raise DataError(f"{path}:{at}: {label}: tóm tắt khai {n_sum} khung, log có {len(numbers)} dòng khung" + tag)
    if max_frames is not None and n_sum > max_frames:
        raise DataError(f"{path}:{at}: {label}: {n_sum} khung > {max_frames}" + tag)
    if frames[-1]["deferred"] != 0:
        raise DataError(f"{path}:{rows[-1][0]}: {label}: khung kết thúc {n_sum} còn {frames[-1]['deferred']} path hoãn"
                        + tag)
    early = [f["frame"] for f in frames[:-1] if f["deferred"] == 0]
    if early:
        raise DataError(f"{path}:{rows[0][0]}: {label}: khung {early[0]} đã hết path hoãn nhưng chuỗi chưa kết thúc"
                        + tag)
    return frames


def check_ip9_bound(path, n, r, s, summ, fix1):
    """[ip9sum.bound], [ip9sum.caps] của một dòng `ip9sum` (mục 1 của Codex pathb9-r2)."""
    where = f"{path}:{n}: vòng {r}: ip9sum {s}"
    paths, total, bound = summ["paths"], summ["sum_caps"], summ["bound"]
    if total > paths * U_PATH:
        raise DataError(f"{where}: sum_caps={total} > paths · U_PATH = {paths * U_PATH} [ip9sum.caps]")
    if fix1:
        top_low = total if paths == 1 else -(-2 * total // paths)
        lo, hi = FRAME_UNITS + top_low, FRAME_UNITS + min(total, 2 * U_PATH)
        if not lo <= bound <= hi:
            raise DataError(f"{where}: bound={bound} ngoài khoảng suy từ sum_caps={total} (log fix1, không có cap): "
                            f"{lo}..{hi} [ip9sum.bound]")
        return
    c1, c2 = summ["cap1"], summ["cap2"]
    if bound != FRAME_UNITS + c1 + c2:
        raise DataError(f"{where}: bound={bound} khác {FRAME_UNITS} + cap1 + cap2 = {FRAME_UNITS + c1 + c2} "
                        f"[ip9sum.bound]")
    if paths == 1:
        ok = c2 == 0 and c1 == total and c1 <= U_PATH
    else:
        ok = c2 <= c1 <= U_PATH and c1 + c2 <= total <= c1 + (paths - 1) * c2
    if not ok:
        raise DataError(f"{where}: cap1={c1} cap2={c2} sum_caps={total} paths={paths} không là hai cap lớn nhất của "
                        f"{paths} cap ≤ U_PATH (cần cap2 ≤ cap1 ≤ {U_PATH}, cap1 + cap2 ≤ sum_caps ≤ cap1 + "
                        f"(paths − 1)·cap2) [ip9sum.caps]")


def validate_path(path, rounds_wanted, rounds, snaps, clk, eof, check_order=True, fix1=False):
    """Kiểm cấu trúc và mọi ô E của bảng ràng buộc chéo. Sai ⇒ `DataError` (mã ô ở cuối thông báo). Trả
    `{vòng: dữ liệu đã chuẩn hoá}`: `hit[cảnh]`, `miss[(ca, khối)]`, `reject`, `bsum[(kịch bản, đợt)]`,
    `bframes[(kịch bản, đợt)]`, `tess[ca]`, `acount[ca]`, `hitv[cảnh]`, `ip9[kịch bản]`, `ip9sum[kịch bản]`.
    `check_order=False` chỉ để đọc lại log cũ của b9 (trước sửa thứ tự): bỏ kiểm số vòng và thứ tự của `hit`/`miss`.
    `fix1=True`: log của kit b9 fix1 (`ip9sum` không có cap; xem đầu phần)."""
    if clk is None:
        raise DataError(f"{path}:1: thiếu dòng CLK_TCK")
    extra = sorted(r for r in set(rounds) | set(snaps) if not 0 <= r < rounds_wanted)
    if extra:
        raise DataError(f"{path}:{eof}: vòng {extra[0]} ngoài {rounds_wanted} vòng đã cấu hình")
    out = {}
    for r in range(rounds_wanted):
        where = f"{path}:{eof}: vòng {r}"
        for kind in ("start", "done"):
            if kind not in snaps.get(r, {}):
                raise DataError(f"{where}: thiếu dòng ảnh chụp {kind}")
        start, done = snaps[r]["start"], snaps[r]["done"]
        if not done.uptime > start.uptime:
            raise DataError(f"{path}:{done.line}: vòng {r}: uptime không tăng")
        for a, b in ((start.cpu, done.cpu), (start.tree, done.tree)):
            if any(y < x for x, y in zip(a, b)):
                raise DataError(f"{path}:{done.line}: vòng {r}: bộ đếm giảm")
        d = rounds.get(r)
        if d is None or set(d["parts"]) != {"frame_report", "probe"}:
            raise DataError(f"{where}: thiếu phần frame_report hay probe")
        for flag, text in [("done", "PATHM done"), ("end_tess", "PROBE end tess"), ("end_frame", "PROBE end frame")]:
            if flag not in d["flags"]:
                raise DataError(f"{where}: thiếu dòng `{text}` (lần chạy dừng giữa chừng hay SKIPPED?)")
        o = {}

        def one_each(rows, keyf, keys, label):
            table = {}
            for n, f in rows:
                k = keyf(f)
                if k in table:
                    raise DataError(f"{path}:{n}: vòng {r}: {label} {k} lặp lại (dòng {table[k][0]})")
                table[k] = (n, f)
            for k in keys:
                if k not in table:
                    raise DataError(f"{where}: thiếu {label} {k}")
            return table

        # hit: bốn cảnh, thứ tự xoay theo vòng (frame_report: cảnh thứ k là HIT_ALL[(k + vòng) % 4]).
        hit = one_each(d["hit"], lambda f: f["scene"], HIT_ALL, "hit")
        miss = one_each(d["miss"], lambda f: (f["case"], f["kind"]), [(c, k) for c in MISS_CASES for k in ("miss", "hit")],
                        "miss")
        reject = one_each(d["reject"], lambda f: f["scenario"], [REJECT], "reject")
        if check_order:
            want = [HIT_ALL[(k + r) % len(HIT_ALL)] for k in range(len(HIT_ALL))]
            got = [f["scene"] for _, f in d["hit"]]
            if got != want:
                raise DataError(f"{path}:{d['hit'][0][0]}: vòng {r}: thứ tự cảnh hit {got}, cần {want} (xoay theo vòng) "
                                f"[fr.order]")
            kinds = ["miss", "hit"] if r % 2 == 0 else ["hit", "miss"]
            want = [(c, k) for c in MISS_CASES for k in kinds]
            got = [(f["case"], f["kind"]) for _, f in d["miss"]]
            if got != want:
                raise DataError(f"{path}:{d['miss'][0][0]}: vòng {r}: thứ tự khối miss/hit {got}, cần {want} (đảo theo "
                                f"vòng, 7.1) [fr.order]")
            for n, f in d["hit"] + d["miss"] + d["reject"]:
                if f["round"] != r:
                    raise DataError(f"{path}:{n}: vòng {r}: dòng ghi round={f['round']} (thiếu --first-round?) "
                                    f"[fr.round]")
        for n, f in d["hit"]:
            s = f["scene"]
            if f["frames"] != PATH_FRAMES:
                raise DataError(f"{path}:{n}: vòng {r}: hit {s} frames={f['frames']}, cần {PATH_FRAMES} [fr.frames]")
            if f["paths"] != HIT_PATHS[s]:
                raise DataError(f"{path}:{n}: vòng {r}: hit {s} paths={f['paths']}, cần {HIT_PATHS[s]} (cảnh base "
                                f"phải có paths=0) [hit.paths]")
            if f["verts"] != HIT_CLOSED[s]:
                raise DataError(f"{path}:{n}: vòng {r}: hit {s} verts={dash(f['verts'])}, cần V dạng đóng đăng ký "
                                f"{dash(HIT_CLOSED[s])} [hit.verts]")
        for n, f in d["miss"] + d["reject"]:
            kind = "miss" if "case" in f else "reject"
            label = f"miss {f['case']} {f['kind']}" if kind == "miss" else f"reject {f['scenario']}"
            if f["frames"] != PATH_FRAMES:
                raise DataError(f"{path}:{n}: vòng {r}: {label} frames={f['frames']}, cần {PATH_FRAMES} [fr.frames]")
            if not f["budget_errors"] <= f["errors"] <= f["frames"]:
                raise DataError(f"{path}:{n}: vòng {r}: {label}: cần budget_errors ≤ errors ≤ frames "
                                f"({f['budget_errors']}, {f['errors']}, {f['frames']}) [{kind}.errors]")
            if kind == "miss":
                if f["lines"] != MISS_CASES[f["case"]]:
                    raise DataError(f"{path}:{n}: vòng {r}: {label}: lines={f['lines']}, cần {MISS_CASES[f['case']]} "
                                    f"[miss.lines]")
                if f["segments"] != f["lines"] + 1:
                    raise DataError(f"{path}:{n}: vòng {r}: {label}: segments={f['segments']}, cần lines + 1 = "
                                    f"{f['lines'] + 1} [miss.segments]")
                if f["dropped"] > f["frames"]:
                    raise DataError(f"{path}:{n}: vòng {r}: {label}: dropped={f['dropped']} > frames={f['frames']} "
                                    f"(một path mỗi khung) [miss.dropped]")
            else:
                if f["paths"] != BURSTS[REJECT]:
                    raise DataError(f"{path}:{n}: vòng {r}: reject paths={f['paths']}, cần {BURSTS[REJECT]} "
                                    f"[reject.paths]")
                if f["dropped"] > f["frames"] * f["paths"]:
                    raise DataError(f"{path}:{n}: vòng {r}: {label}: dropped={f['dropped']} > frames · paths = "
                                    f"{f['frames'] * f['paths']} [reject.dropped]")
        o["hit"] = {k: f for k, (_, f) in hit.items()}
        o["miss"] = {k: f for k, (_, f) in miss.items()}
        o["reject"] = reject[REJECT][1]
        # burst: bsum cho mỗi (kịch bản, đợt), khung bframe khớp tóm tắt.
        bsum = one_each(d["bsum"], lambda f: (f["scenario"], f["burst"]),
                        [(s, b) for s in HEADLESS_BURSTS for b in BURST_IDS], "bsum")
        for n, f in d["bsum"]:
            if f["burst"] not in BURST_IDS:
                raise DataError(f"{path}:{n}: vòng {r}: bsum đợt {f['burst']} ngoài {BURST_IDS} [bframe.burst]")
            if f["paths"] != BURSTS[f["scenario"]]:
                raise DataError(f"{path}:{n}: vòng {r}: bsum {f['scenario']} paths={f['paths']}, cần "
                                f"{BURSTS[f['scenario']]} [bsum.paths]")
        groups = {}
        for n, f in d["bframe"]:
            s = f["scenario"]
            if (s, f["burst"]) not in bsum:
                raise DataError(f"{path}:{n}: vòng {r}: bframe của ({s}, đợt {f['burst']}) không có bsum "
                                f"[bframe.burst]")
            if f["scale"] != BURST_SCALES[s]:
                raise DataError(f"{path}:{n}: vòng {r}: bframe {s} scale={float(f['scale']):g}, kịch bản {s} đăng ký scale "
                                f"{BURST_SCALES[s]:g} (7.1) [bframe.scale]")
            if f["deferred"] > BURSTS[s] or f["dropped"] > BURSTS[s]:
                raise DataError(f"{path}:{n}: vòng {r}: bframe {s} khung {f['frame']}: deferred={f['deferred']}, "
                                f"dropped={f['dropped']} > {BURSTS[s]} path [bframe.counts]")
            groups.setdefault((s, f["burst"]), []).append((n, f))
        o["bsum"] = {k: f for k, (_, f) in bsum.items()}
        o["bframes"] = {k: _frames_of(path, groups.get(k, []), f"vòng {r}: bframe {k[0]} đợt {k[1]}",
                                      (f["frames"], n), "bframe.frames")
                        for k, (n, f) in bsum.items()}
        # probe: tess, acount, hitv theo khoá; ip9 khớp ip9sum.
        tess = d["tess"]
        for c in TESS_CASES:
            if c not in tess:
                raise DataError(f"{where}: thiếu tess {c}")
            n, f = tess[c]
            at = f"{path}:{n}: vòng {r}: tess {c}"
            if not TESS_REPS[0] <= f["reps"] <= TESS_REPS[1]:
                raise DataError(f"{at} reps={f['reps']} ngoài {TESS_REPS} [tess.reps]")
            if f["ns_max"] < f["ns_median"]:
                raise DataError(f"{at} ns_max < ns_median [tess.ns]")
            if not median_fits_reps(f):
                raise DataError(f"{at}: ns_median={num(f['ns_median'], 'f')} không là trung vị của {f['reps']} lần đo ns "
                                f"nguyên (lẻ ⇒ nguyên, chẵn ⇒ bội 0,5) [tess.median]")
            why = stop_rule_problem(f["reps"], f["ns_median"], f["ns_max"])
            if why:
                raise DataError(f"{at}: probe không thể {why} (ns_median={num(f['ns_median'], 'f')}, ns_max={f['ns_max']}) "
                                f"[tess.target]")
            if f["scale"] != tess_scale(c):
                raise DataError(f"{at}: scale={float(f['scale']):g} khác hậu tố tên ca (scale {float(tess_scale(c)):g}) "
                                f"[tess.scale]")
            if f["segments"] != tess_segments(c):
                raise DataError(f"{at}: segments={f['segments']}, ca đăng ký có {tess_segments(c)} đoạn "
                                f"[tess.segments]")
            v, i = f["verts"], f["indices"]
            if f["result"] == "ok":
                if v is None or i is None or v == 0 or i == 0 or i % 3:
                    raise DataError(f"{at}: result=ok cần verts, indices là số > 0 và indices chia hết cho 3 "
                                    f"(verts={dash(v)}, indices={dash(i)}) [tess.result]")
                if f["u_full"] != f["units"] or f["units"] > U_PATH:
                    raise DataError(f"{at}: result=ok cần u_full = units ≤ U_PATH (units={f['units']}, "
                                    f"u_full={dash(f['u_full'])}) [tess.units]")
            else:
                if v is not None or i is not None:
                    raise DataError(f"{at}: result=err cần verts=- và indices=- (verts={dash(v)}, indices={dash(i)}) "
                                    f"[tess.result]")
                if f["units"] > U_PATH or (f["u_full"] is not None and f["u_full"] <= U_PATH):
                    raise DataError(f"{at}: result=err cần units ≤ U_PATH và u_full `-` hay > U_PATH (units="
                                    f"{f['units']}, u_full={dash(f['u_full'])}) [tess.units]")
        for c in ACOUNT_CASES:
            if c not in d["acount"]:
                raise DataError(f"{where}: thiếu acount {c}")
            n, f = d["acount"][c]
            if f["result"] == "ok":
                if f["weight"] != ACTIVITY_COUNT:
                    raise DataError(f"{path}:{n}: vòng {r}: acount {c} weight={f['weight']}, cần {ACTIVITY_COUNT} "
                                    f"[acount.weight]")
                if not TESS_REPS[0] <= f["reps"] <= TESS_REPS[1]:
                    raise DataError(f"{path}:{n}: vòng {r}: acount {c} reps={f['reps']} ngoài {TESS_REPS} "
                                    f"[acount.reps]")
                if not median_fits_reps(f):
                    raise DataError(f"{path}:{n}: vòng {r}: acount {c} ns_median={num(f['ns_median'], 'f')} không là "
                                    f"trung vị của {f['reps']} lần đo ns nguyên (lẻ ⇒ nguyên, chẵn ⇒ bội 0,5) "
                                    f"[acount.median]")
                why = stop_rule_problem(f["reps"], f["ns_median"])
                if why:
                    raise DataError(f"{path}:{n}: vòng {r}: acount {c}: probe không thể {why} [acount.target]")
                if abs(f["ns_per_step"] - f["ns_median"] / f["steps"]) > Q(0.006):
                    raise DataError(f"{path}:{n}: vòng {r}: acount {c} ns_per_step={float(f['ns_per_step'])} khác "
                                    f"ns_median/steps = {num(f['ns_median'] / f['steps'], '.4f')} [acount.ns_per_step]")
        for s in HIT_SCENES:
            if s not in d["hitv"]:
                raise DataError(f"{where}: thiếu hitv {s}")
            n, f = d["hitv"][s]
            at = f"{path}:{n}: vòng {r}: hitv {s}"
            if f["paths"] != HIT_PATHS[s]:
                raise DataError(f"{at} paths={f['paths']}, cần {HIT_PATHS[s]} [hitv.paths]")
            if f["closed_verts"] != HIT_CLOSED[s]:
                raise DataError(f"{at} closed_verts={dash(f['closed_verts'])}, cần V dạng đóng đăng ký "
                                f"{dash(HIT_CLOSED[s])} [hitv.closed]")
            if f["bytes"] != 12 * f["verts"] + 4 * f["indices"] + 32 * f["paths"]:
                raise DataError(f"{at} bytes={f['bytes']} khác 12V+4I+32P = "
                                f"{12 * f['verts'] + 4 * f['indices'] + 32 * f['paths']} [hitv.bytes]")
            if f["indices"] % 3 or (f["verts"] == 0) != (f["indices"] == 0):
                raise DataError(f"{at}: verts={f['verts']} indices={f['indices']}: lưới tam giác cần indices chia hết "
                                f"cho 3 và V = 0 ⇔ I = 0 [hitv.mesh]")
        o["tess"] = {k: f for k, (_, f) in tess.items()}
        o["acount"] = {k: f for k, (_, f) in d["acount"].items()}
        o["hitv"] = {k: f for k, (_, f) in d["hitv"].items()}
        ip9rows = {}
        for n, f in d["ip9"]:
            ip9rows.setdefault(f["scenario"], []).append((n, f))
        o["ip9"], o["ip9sum"] = {}, {}
        for s in BURSTS:
            if s not in d["ip9sum"]:
                raise DataError(f"{where}: thiếu ip9sum {s}")
            n, summ = d["ip9sum"][s]
            if summ["paths"] != BURSTS[s]:
                raise DataError(f"{path}:{n}: vòng {r}: ip9sum {s} paths={summ['paths']}, cần {BURSTS[s]} "
                                f"[ip9sum.paths]")
            frames = _frames_of(path, ip9rows.get(s, []), f"vòng {r}: ip9 {s}", (summ["frames"], n), "ip9.frames",
                                IP9_MAX_FRAMES)
            for (fn, f) in ip9rows[s]:
                if f["bound"] != summ["bound"]:
                    raise DataError(f"{path}:{fn}: vòng {r}: ip9 {s} khung {f['frame']} bound={f['bound']} khác tóm "
                                    f"tắt {summ['bound']} [ip9.bound_line]")
                if f["result"] != "ok" and s != REJECT:
                    raise DataError(f"{path}:{fn}: vòng {r}: ip9 {s} khung {f['frame']} result={f['result']}: chỉ B4 "
                                    f"được lỗi Budget [ip9.result]")
                if f["hits"] + f["misses"] > BURSTS[s] or f["deferred"] > f["misses"]:
                    raise DataError(f"{path}:{fn}: vòng {r}: ip9 {s} khung {f['frame']}: hits={f['hits']} misses="
                                    f"{f['misses']} deferred={f['deferred']}: cần hits + misses ≤ {BURSTS[s]} path và "
                                    f"deferred ≤ misses [ip9.counts]")
            if summ["max_units"] != max(f["units"] for f in frames):
                raise DataError(f"{path}:{n}: vòng {r}: ip9sum {s} max_units={summ['max_units']} khác max của khung "
                                f"{max(f['units'] for f in frames)} [ip9sum.max]")
            over = sum(f["units"] > f["bound"] for f in frames)
            if summ["over"] != over:
                raise DataError(f"{path}:{n}: vòng {r}: ip9sum {s} over={summ['over']} khác số khung vượt cận tính lại "
                                f"{over} [ip9sum.over]")
            check_ip9_bound(path, n, r, s, summ, fix1)
            o["ip9"][s], o["ip9sum"][s] = frames, summ
        out[r] = o
    check_snapshots(path, snaps, clk, rounds_wanted)
    return out


def key_status(values, limit):
    """Trạng thái một khoá thời gian từ mẫu hợp lệ của nó (xem đầu phần)."""
    if len(values) < MIN_CLEAN_PATH:
        return INSUFFICIENT
    med = statistics.median(values)
    limit = Q(limit)
    if med > limit and min(values) > limit:
        return FAIL
    if med <= limit:
        return PASS
    return INSUFFICIENT


def row_verdict(statuses, required):
    """Kết luận một hàng từ trạng thái các khoá: KHÔNG ĐẠT thắng; ĐẠT khi mọi khoá bắt buộc ĐẠT."""
    if any(s == FAIL for s in statuses.values()):
        return FAIL
    if required and all(statuses.get(k) == PASS for k in required):
        return PASS
    return INSUFFICIENT


def limit_verdict(values_by_key, limit, required):
    """Quy tắc một lượt của hàng thời gian: `values_by_key[khoá]` = mẫu hợp lệ; khoá bắt buộc thiếu ⇒ không có mẫu."""
    return row_verdict({k: key_status(values_by_key.get(k, []), limit) for k in required}, required)


def combine(first, second):
    """Hai lượt của một hàng: cùng ĐẠT, cùng KHÔNG ĐẠT, cùng BÁO SỐ ⇒ giữ; còn lại CHƯA ĐỦ DỮ LIỆU."""
    if first == second and first in (PASS, FAIL, REPORT):
        return first
    return INSUFFICIENT


def stats(values):
    """`(trung vị, nhỏ nhất, lớn nhất)`; rỗng ⇒ `(None, None, None)`."""
    if not values:
        return None, None, None
    return statistics.median(values), min(values), max(values)


def rng(st, spec=".1f"):
    med, lo, hi = st
    if med is None:
        return "—"
    return f"{num(med, spec)} [{num(lo, spec)}..{num(hi, spec)}]"


class _Diff:
    """Dấu "lệch giữa các vòng" của `same()` (mục 5 của Codex pathb9-r2): khác `None`, là "không có số" hợp lệ."""

    def __repr__(self):
        return "≠"


DIFF = _Diff()


def dash(v):
    if v is DIFF:
        return "≠"
    return "-" if v is None else v


def path_analysis(data, loads):
    """Mọi bảng và kết luận một lượt `path` từ dữ liệu đã kiểm (`validate_path`). Trả `(dòng in, kết luận theo hàng,
    số lệch tất định)`."""
    out = []
    order = sorted(data)
    clean = [r for r in order if not loaded(loads[r])]
    mismatches = []
    verdicts = {}
    keylines = []

    def same(label, values):
        """Giá trị tất định qua mọi vòng; lệch ⇒ ghi lệch, trả `DIFF` (không bao giờ `None`: `None` là "không có số")."""
        vals = [values(r) for r in order]
        if any(v != vals[0] for v in vals[1:]):
            mismatches.append(label)
            return DIFF
        return vals[0]

    def note(row, key, status, n, reason=""):
        keylines.append(f"PATH_KEY {row} {key}={status} mẫu={n}" + (f" ({reason})" if reason else ""))
        return status

    # Tính nhất quán [tess.det] của TỪNG ca `tess` trước mọi hàng dùng nó (b9 fix3, mục 5 của Codex pathb9-r3): probe
    # lệch giữa các vòng không xác nhận gì ở `miss_stroke_per_segment` lẫn `ns_le_u`. Mỗi ca lệch ghi đúng một lần.
    det_keys = ("segments", "scale", "tol", "result", "verts", "indices", "units", "u_full")
    tess_det = {case: same(f"tess {case} {'/'.join(det_keys)} [tess.det]",
                           lambda r: tuple(data[r]["tess"][case][k] for k in det_keys))
                for case in TESS_CASES}
    tess_fixed = {case: None if v is DIFF else dict(zip(det_keys, v)) for case, v in tess_det.items()}

    out.append(f"Vòng sạch (tải_ngoài < {LOAD:.1f}): {len(clean)}/{len(order)}"
               + ("" if len(clean) >= MIN_CLEAN_PATH else
                  f" — ít hơn {MIN_CLEAN_PATH}: mọi hàng thời gian là {INSUFFICIENT}"))

    # --- hit_cpu_per_vertex, create_buffer_init (phần cảnh) ---
    out += ["", "## Khung có path, cache trúng (`hit`): CPU thêm mỗi đỉnh = (p50 `encode_ns` cảnh − p50 nền) / V", "",
            "| cảnh | path | V (probe) | I (probe) | Δ byte instance | 12V+4I+32P (probe) | V đóng | khớp | mẫu | "
            "Δencode ns/đỉnh | Δ(encode+upload) ns/đỉnh | Δrender ns/đỉnh | Δupload µs/khung | Δupload µs/MiB | Δbuffer |",
            "|---|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|"]
    hit_status, upload_status, hit_notes = {}, {}, []
    for scene in HIT_SCENES:
        probe = same(f"hitv {scene} [hitv.det]", lambda r: tuple(sorted(data[r]["hitv"][scene].items())))
        dbytes = same(f"hit {scene} Δinstance_bytes [hit.det]",
                      lambda r: data[r]["hit"][scene]["instance_bytes"] - data[r]["hit"]["base"]["instance_bytes"])
        paths = same(f"hit {scene} paths [hit.det]", lambda r: data[r]["hit"][scene]["paths"])
        ex_verts = same(f"hit {scene} verts [hit.det]", lambda r: data[r]["hit"][scene]["verts"])
        dbuf = same(f"hit {scene} Δbuffers [hit.det]",
                    lambda r: data[r]["hit"][scene]["buffers"] - data[r]["hit"]["base"]["buffers"])
        p = dict(probe) if probe is not DIFF else None
        reasons = []
        if probe is DIFF:
            reasons.append("probe lệch giữa các vòng [hitv.det]")
        diffs = [k for k, v in (("Δbyte", dbytes), ("path", paths), ("V", ex_verts), ("Δbuffer", dbuf)) if v is DIFF]
        if diffs:
            reasons.append(f"ví dụ lệch giữa các vòng ({', '.join(diffs)}) [hit.det]")
        if p is not None:
            if not (p["hits"] == p["paths"] and p["misses"] == 0 and p["culled"] == 0 and p["dropped"] == 0):
                reasons.append(f"probe hits={p['hits']} misses={p['misses']} culled={p['culled']} "
                               f"dropped={p['dropped']} (cần hits = {p['paths']} path, còn lại 0) [hitv.cache]")
            if p["verts"] == 0:
                reasons.append("V = 0")
            if paths is not DIFF and paths != p["paths"]:
                reasons.append(f"số path của ví dụ {paths} khác probe {p['paths']} [hit.bytes]")
            if dbytes is not DIFF and not dbytes == p["bytes"] == p["instance_bytes"]:
                reasons.append(f"Δbyte {dbytes} / 12V+4I+32P {p['bytes']} / byte probe {p['instance_bytes']} không khớp "
                               f"[hit.bytes]")
            if p["closed_verts"] is not None and p["closed_verts"] != p["verts"]:
                reasons.append(f"V đóng {p['closed_verts']} khác V {p['verts']} [hitv.v_closed]")
            if ex_verts is not DIFF and ex_verts is not None and ex_verts != p["verts"]:
                reasons.append(f"V của ví dụ {ex_verts} khác probe {p['verts']} [hitv.v_closed]")
        ok = not reasons
        verts = p["verts"] if p else None
        rows = {"enc": [], "eu": [], "ren": [], "up": [], "upmib": []}
        for r in clean:
            h, b = data[r]["hit"][scene], data[r]["hit"]["base"]
            if h["dropped"] or b["dropped"]:
                continue
            if h["upload_p50_ns"] is not None and b["upload_p50_ns"] is not None:
                up = h["upload_p50_ns"] - b["upload_p50_ns"]
                rows["up"].append(Fraction(up, 1000))
                if dbytes is not DIFF and dbytes:
                    rows["upmib"].append(Fraction(up, 1000) / Fraction(dbytes, 2**20))
            if h["encode_p50_ns"] is None or b["encode_p50_ns"] is None or not verts:
                continue
            enc = h["encode_p50_ns"] - b["encode_p50_ns"]
            rows["enc"].append(Fraction(enc, verts))
            if h["upload_p50_ns"] is not None and b["upload_p50_ns"] is not None:
                rows["eu"].append(Fraction(enc + h["upload_p50_ns"] - b["upload_p50_ns"], verts))
            if h["render_p50_ns"] is not None and b["render_p50_ns"] is not None:
                rows["ren"].append(Fraction(h["render_p50_ns"] - b["render_p50_ns"], verts))
        if ok:
            hit_status[scene] = note("hit_cpu_per_vertex", scene, key_status(rows["enc"], HIT_LIMIT_NS),
                                     len(rows["enc"]))
        else:
            hit_status[scene] = note("hit_cpu_per_vertex", scene, INSUFFICIENT, len(rows["enc"]), "; ".join(reasons))
        n_up = len(rows["up"])
        upload_status[scene] = note("create_buffer_init", scene, REPORT if n_up >= MIN_CLEAN_PATH else INSUFFICIENT,
                                    n_up)
        out.append(f"| {scene} | {dash(paths)} | {dash(verts)} | {dash(p['indices'] if p else None)} | {dash(dbytes)} | "
                   f"{dash(p['bytes'] if p else None)} | {dash(p['closed_verts'] if p else None)} | "
                   f"{'có' if ok else 'KHÔNG'} | {len(rows['enc'])} | {rng(stats(rows['enc']), '.2f')} | "
                   f"{rng(stats(rows['eu']), '.2f')} | {rng(stats(rows['ren']), '.2f')} | {rng(stats(rows['up']), '.1f')} | "
                   f"{rng(stats(rows['upmib']), '.1f')} | {dash(dbuf)} |")
        if not ok:
            hit_notes.append(f"- {scene}: không dùng số: {'; '.join(reasons)}.")
    if hit_notes:
        out += [""] + hit_notes
    verdicts["hit_cpu_per_vertex"] = row_verdict(hit_status, HIT_SCENES)

    # --- miss_stroke_per_segment ---
    out += ["", "## Trượt cache một path mỗi khung (`miss`): ns/đoạn = (p50 `encode_ns` miss − p50 hit) / số đoạn vẽ", "",
            "| ca | đoạn vẽ | từ chối | vòng không hợp lệ | mẫu Δ / probe | Δencode ns/đoạn | Δrender ns/đoạn | "
            "probe `tessellate` ns/đoạn | probe units | trạng thái Δ / probe |",
            "|---|---:|---|---|---:|---:|---:|---:|---:|---|"]
    miss_status, direct_status, required = {}, {}, []
    for case, lines in MISS_CASES.items():
        cls = {}
        for r in order:
            m, h = data[r]["miss"][(case, "miss")], data[r]["miss"][(case, "hit")]
            if all(x["errors"] == x["budget_errors"] == x["frames"] and x["dropped"] == x["frames"] for x in (m, h)):
                cls[r] = "từ chối"
            elif all(x["errors"] == 0 and x["dropped"] == 0 for x in (m, h)):
                cls[r] = "sạch"
            else:
                cls[r] = (f"lỗi ngoài dự kiến hay một phần (miss {m['errors']}/{m['budget_errors']}/{m['dropped']}, "
                          f"hit {h['errors']}/{h['budget_errors']}/{h['dropped']})")
        rejected = {r for r in order if cls[r] == "từ chối"}
        bad = [f"{r}: {cls[r]}" for r in order if cls[r] not in ("từ chối", "sạch")]
        enc, ren, probe = [], [], []
        fixed = tess_fixed[MISS_PROBE[case]]
        for r in clean:
            m, h = data[r]["miss"][(case, "miss")], data[r]["miss"][(case, "hit")]
            if cls[r] == "sạch" and m["encode_p50_ns"] is not None and h["encode_p50_ns"] is not None:
                enc.append(Fraction(m["encode_p50_ns"] - h["encode_p50_ns"], lines))
                if m["render_p50_ns"] is not None and h["render_p50_ns"] is not None:
                    ren.append(Fraction(m["render_p50_ns"] - h["render_p50_ns"], lines))
            # Mẫu probe chỉ khi ca probe nhất quán giữa các vòng và kết quả `ok`.
            if fixed is not None and fixed["result"] == "ok":
                probe.append(Fraction(data[r]["tess"][MISS_PROBE[case]]["ns_median"]) / lines)
        units = DIFF if fixed is None else fixed["units"]
        if rejected and len(rejected) != len(order):
            mismatches.append(f"miss {case} từ chối ở {len(rejected)}/{len(order)} vòng [miss.det]")
            label = "≠"
            miss_status[case] = note("miss_stroke_per_segment", case, INSUFFICIENT, len(enc),
                                     "từ chối ở một số vòng [miss.det]")
            required.append(case)
        elif rejected:
            label = "có (U_PATH, D-2)" if case in MISS_EXPECTED_REJECT else "có, NGOÀI DỰ KIẾN"
            if case in MISS_EXPECTED_REJECT:
                miss_status[case] = note("miss_stroke_per_segment", case, NA, 0, "bị từ chối như dự kiến")
            else:
                miss_status[case] = note("miss_stroke_per_segment", case, INSUFFICIENT, 0, "bị từ chối ngoài dự kiến")
                required.append(case)
        else:
            label = "không"
            required.append(case)
            miss_status[case] = note("miss_stroke_per_segment", case, key_status(enc, MISS_LIMIT_NS), len(enc),
                                     "; ".join(bad))
            if fixed is None:
                direct_status[case] = note("miss_stroke_per_segment", f"{case}:probe", INSUFFICIENT, 0,
                                           f"probe {MISS_PROBE[case]} lệch giữa các vòng [tess.det]")
            else:
                direct_status[case] = note("miss_stroke_per_segment", f"{case}:probe",
                                           key_status(probe, MISS_LIMIT_NS), len(probe))
        out.append(f"| {case} | {lines} | {label} | {'; '.join(bad) if bad else '—'} | {len(enc)} / {len(probe)} | "
                   f"{rng(stats(enc))} | {rng(stats(ren))} | {rng(stats(probe))} | {dash(units)} | "
                   f"{miss_status[case]} / {direct_status.get(case, '—')} |")
    # Δencode gồm cả việc ngoài tessellation: KHÔNG ĐẠT chỉ khi cùng ca có probe đo thẳng cũng KHÔNG ĐẠT.
    if any(miss_status[c] == FAIL and direct_status.get(c) == FAIL for c in MISS_CASES):
        v = FAIL
    elif required and all(miss_status[c] == PASS for c in required):
        v = PASS
    else:
        v = INSUFFICIENT
    verdicts["miss_stroke_per_segment"] = v

    # --- ns_le_u ---
    out += ["", "## `tessellate_ns` so với `tessellate_units` (probe, mọi ca; D-4: ns ≤ u)", "",
            "| ca | đoạn | kết quả | units | u đầy đủ | mẫu | ns trung vị | ns/u | ns/u lần chậm nhất | ns/đoạn | trạng thái |",
            "|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---|"]
    ratio_status = {}
    for case in TESS_CASES:
        det = tess_det[case]
        ns = [data[r]["tess"][case]["ns_median"] for r in clean]
        slow = [data[r]["tess"][case]["ns_max"] for r in clean]
        if det is DIFF:
            ratios, reason, units, segs, result, u_full = [], "lệch giữa các vòng [tess.det]", None, None, "≠", None
        else:
            values = dict(zip(det_keys, det))
            result, units, u_full, segs = values["result"], values["units"], values["u_full"], values["segments"]
            ratios = [Fraction(x) / units for x in ns] if units else []
            reason = "" if units else "units = 0: không có tỉ số"
        status = key_status(ratios, RATIO_LIMIT) if not reason else INSUFFICIENT
        ratio_status[case] = note("ns_le_u", case, status, len(ratios), reason)
        slow_ratio = Fraction(max(slow), units) if slow and units else None
        out.append(f"| {case} | {dash(segs)} | {result} | {dash(units)} | {dash(u_full)} | {len(ratios)} | "
                   f"{rng(stats(ns), '.0f')} | {rng(stats(ratios), '.3f')} | "
                   f"{'—' if slow_ratio is None else num(slow_ratio, '.3f')} | "
                   f"{rng(stats([Fraction(x) / segs for x in ns] if segs else []), '.1f')} | {status} |")
    verdicts["ns_le_u"] = row_verdict(ratio_status, TESS_CASES)

    # --- acount ---
    out += ["", f"## Chi phí đếm `A` (`Prepared::sweep_activity`) mỗi bước, so với `ACTIVITY_COUNT` = {ACTIVITY_COUNT}",
            "", "| ca | kết quả | bước | A | mẫu | ns/bước | trạng thái |", "|---|---|---:|---:|---:|---:|---|"]
    step_status = {}
    for case in ACOUNT_CASES:
        det = same(f"acount {case} result/steps/activity [acount.det]",
                   lambda r: tuple(data[r]["acount"][case].get(k) for k in ("result", "steps", "activity")))
        values = [Fraction(data[r]["acount"][case]["ns_median"]) / data[r]["acount"][case]["steps"] for r in clean
                  if data[r]["acount"][case]["result"] == "ok"]
        if det is DIFF:
            status = note("acount", case, INSUFFICIENT, len(values), "lệch giữa các vòng [acount.det]")
            det = ("≠", None, None)
        elif det[0] != "ok":
            status = note("acount", case, INSUFFICIENT, 0, "prepare lỗi (result=err): không có số")
        else:
            status = note("acount", case, key_status(values, ACTIVITY_COUNT), len(values))
        step_status[case] = status
        out.append(f"| {case} | {det[0]} | {dash(det[1])} | {dash(det[2])} | {len(values)} | "
                   f"{rng(stats(values), '.1f')} | {status} |")
    verdicts["acount"] = row_verdict(step_status, ACOUNT_CASES)

    # --- ip9, ip11_frames, create_buffer_init (phần đợt) ---
    out += ["", "## Nhiều path trượt cache cùng khung (`burst`, đợt đo; B1..B3 headless, ngân sách cửa sổ; B4 offscreen)",
            "", "| kịch bản | path | khung tới hết hàng | app tự xin | Σ hoãn | Σ bỏ | `frame_ns` lớn nhất ms | "
            "`encode_ns` lớn nhất ms | `upload_ns` lớn nhất ms | probe: khung | công lớn nhất | cận I-P9 | vượt |",
            "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|"]
    ip9_status, ip11_status = {}, {}
    for name, paths in BURSTS.items():
        s9 = same(f"ip9sum {name} [ip9sum.det]",
                  lambda r: tuple(data[r]["ip9sum"][name].get(k)
                                  for k in ("frames", "max_units", "bound", "over", "sum_caps", "cap1", "cap2")))
        seq = same(f"ip9 {name} khung [ip9.det]",
                   lambda r: tuple(tuple(f[k] for k in ("units", "deferred", "misses", "hits", "result"))
                                   for f in data[r]["ip9"][name]))
        if s9 is DIFF or seq is DIFF:
            ip9_status[name] = note("ip9", name, INSUFFICIENT, len(order),
                                    "lệch giữa các vòng [" + ", ".join(t for t, v in (("ip9sum.det", s9), ("ip9.det", seq))
                                                                       if v is DIFF) + "]")
        else:
            ip9_status[name] = note("ip9", name, FAIL if s9[3] else PASS, len(order))
        probe_cols = ("≠ | ≠ | ≠ | ≠ |" if s9 is DIFF else f"{s9[0]} | {s9[1]} | {s9[2]} | {s9[3]} |")
        if name not in HEADLESS_BURSTS:
            out.append(f"| {name} | {paths} | — (phần `reject`) | — | — | — | — | — | — | {probe_cols}")
            continue
        s11 = same(f"bsum {name} đợt 1 [bsum.det]", lambda r: (data[r]["bsum"][(name, 1)]["frames"],
                                                               data[r]["bsum"][(name, 1)]["app_requested"]))
        sdef = same(f"bframe {name} Σ hoãn [bframe.det]",
                    lambda r: sum(f["deferred"] for f in data[r]["bframes"][(name, 1)]))
        sdrop = same(f"bframe {name} Σ bỏ [bframe.det]",
                     lambda r: sum(f["dropped"] for f in data[r]["bframes"][(name, 1)]))
        lagging = [t for t, v in (("bsum.det", s11), ("bframe.det", sdef), ("bframe.det", sdrop)) if v is DIFF]
        if lagging:
            ip11_status[name] = note("ip11_frames", name, INSUFFICIENT, len(order),
                                     f"lệch giữa các vòng [{', '.join(sorted(set(lagging)))}]")
        else:
            bad11 = s11[0] > paths or s11[1] != 0
            ip11_status[name] = note("ip11_frames", name, FAIL if bad11 else PASS, len(order))
        mx = {"frame_ns": [], "encode_ns": [], "upload_ns": []}
        for r in clean:
            fs = data[r]["bframes"][(name, 1)]
            for k in mx:
                vals = [f[k] for f in fs if f[k] is not None]
                if vals:
                    mx[k].append(Fraction(max(vals), 10**6))
        upload_status[name] = note("create_buffer_init", name,
                                   REPORT if len(mx["upload_ns"]) >= MIN_CLEAN_PATH else INSUFFICIENT,
                                   len(mx["upload_ns"]))
        frames, asked = s11 if s11 is not DIFF else ("≠", "≠")
        out.append(f"| {name} | {paths} | {frames} | {asked} | {dash(sdef)} | {dash(sdrop)} | "
                   f"{rng(stats(mx['frame_ns']), '.2f')} | {rng(stats(mx['encode_ns']), '.2f')} | "
                   f"{rng(stats(mx['upload_ns']), '.2f')} | {probe_cols}")
    # Một kịch bản KHÔNG ĐẠT rõ thắng kịch bản lệch (row_verdict).
    verdicts["ip9"] = row_verdict(ip9_status, list(BURSTS))
    verdicts["ip11_frames"] = row_verdict(ip11_status, HEADLESS_BURSTS)
    keys = HIT_SCENES + HEADLESS_BURSTS
    verdicts["create_buffer_init"] = REPORT if all(upload_status[k] == REPORT for k in keys) else INSUFFICIENT

    # B4 ở offscreen: mỗi khung một list mới, path bị trần chặn ⇒ khung `Err(Budget)`; báo số, không ngưỡng.
    rj = same(f"reject {REJECT} [reject.det]", lambda r: tuple(data[r]["reject"][k]
                                                               for k in ("paths", "frames", "errors", "budget_errors",
                                                                         "dropped")))
    if rj is DIFF:
        all_dropped = "≠"
        rj = ("≠",) * 5
    else:
        all_dropped = "có" if rj[2] == rj[3] == rj[1] and rj[4] == rj[0] * rj[1] else "KHÔNG"
    rj_enc = [Fraction(data[r]["reject"]["encode_p50_ns"], 10**6) for r in clean
              if data[r]["reject"]["encode_p50_ns"] is not None]
    rj_ren = [Fraction(data[r]["reject"]["render_p50_ns"], 10**6) for r in clean
              if data[r]["reject"]["render_p50_ns"] is not None]
    out += ["", f"`reject` ({REJECT}, offscreen, mỗi khung {rj[0]} path mới): {rj[1]} khung, khung lỗi {rj[2]} (lỗi Budget "
            f"{rj[3]}), path bị bỏ {rj[4]}, mọi path bị bỏ ở mọi khung, chỉ lỗi Budget: {all_dropped}; p50 `encode_ns` ms "
            f"{rng(stats(rj_enc), '.3f')}; p50 `render` ms {rng(stats(rj_ren), '.3f')}."]
    out += ["", "## Trạng thái từng khoá (bảng đầy đủ của parser, b9 fix2)"] + machine_block(keylines)
    out += ["", "## Kết luận một lượt (quy tắc đăng ký b9)", "", "| hàng | ngưỡng | kết luận |", "|---|---|---|"]
    limits = {"hit_cpu_per_vertex": "≤ 100 ns/đỉnh (0,1 µs), mọi cảnh H1..H3",
              "miss_stroke_per_segment": "≤ 2.000 ns/đoạn, mọi ca không bị từ chối như dự kiến",
              "ns_le_u": "ns/u ≤ 1, mọi ca", "acount": f"≤ {ACTIVITY_COUNT} ns/bước, mọi ca",
              "ip9": "công mỗi khung ≤ ngân sách + hai path (tất định)",
              "ip11_frames": "khung tới hết hàng ≤ số path, app tự xin = 0 (tất định)",
              "create_buffer_init": "báo số, không ngưỡng (đủ mẫu ⇒ BÁO SỐ)"}
    for row in PATH_ROWS:
        out.append(f"| {row} | {limits[row]} | {verdicts[row]} |")
    out += machine_block([f"PATH_VERDICT_KEY {row}={verdicts[row]}" for row in PATH_ROWS]
                         + [f"PATH_DETERMINISTIC_SAME={int(not mismatches)}"]
                         + [f"PATH_DETERMINISTIC_DIFF {m}" for m in mismatches])
    return out, verdicts, len(mismatches)


def load_path(path, rounds_wanted, check_order=True, fix1=False):
    """Đọc, kiểm (KIT_META, mọi ô E, kể cả 7.1 "Máy") một log `path`. Trả `(dữ liệu, tải từng vòng)`."""
    check_meta(path, "path", ("path",), rounds_wanted)
    rounds, snaps, clk, eof = parse_path(path, SCHEMA_FIX1 if fix1 else SCHEMA)
    data = validate_path(path, rounds_wanted, rounds, snaps, clk, eof, check_order, fix1)
    machine_check(path, snaps)
    loads = {r: round_load(snaps[r], clk[0]) for r in range(rounds_wanted)}
    return data, loads


FIX1_NOTE = ("Đọc theo dạng log của kit b9 fix1 (`--fix1-log`): `ip9sum` không có cap1, cap2 nên cận I-P9 chỉ kiểm theo "
             "khoảng suy từ `sum_caps`; probe fix1 lấy phần tử giữa trên khi số lần lặp chẵn và không kiểm các lần lặp "
             "cùng kết quả (mục 4, 8 của Codex pathb9-r2).")


def path_report(path, rounds_wanted, fix1=False):
    """Báo cáo một lượt `path`. Mã 0, hay 1 khi số tất định khác nhau giữa các vòng."""
    data, loads = load_path(path, rounds_wanted, fix1=fix1)
    print(meta_text(check_meta(path, "path", ("path",), rounds_wanted)) + "\n")
    if fix1:
        print(FIX1_NOTE + "\n")
    print_load_table(loads, list(range(rounds_wanted)))
    print()
    lines, _, bad = path_analysis(data, loads)
    print("\n".join(lines))
    return 1 if bad else 0


def path_verdict_report(paths, rounds_wanted, check_order=True, fix1=False):
    """Hai lượt `path`: báo cáo từng lượt rồi kết luận theo hàng (`combine`). Mã: lớn nhất của các lượt. Chỉ với số
    vòng đăng ký (`PATH_ROUNDS`)."""
    if rounds_wanted != PATH_ROUNDS:
        raise DataError(f"{paths[0]}:1: kết luận hai lượt `path` cần {PATH_ROUNDS} vòng (7.1), --rounds là "
                        f"{rounds_wanted} [run.registered_rounds]")
    distinct_runs(paths, path_mode=True, fix1=fix1)
    loaded_runs = [load_path(p, rounds_wanted, check_order, fix1) for p in paths]
    metas = [check_meta(p, "path", ("path",), rounds_wanted) for p in paths]
    same_meta(paths, metas)
    per_run, codes = [], []
    if fix1:
        print(FIX1_NOTE + "\n")
    for k, (path, (data, loads)) in enumerate(zip(paths, loaded_runs), 1):
        print(f"# Lượt path {k}: {path}\n")
        print(meta_text(metas[k - 1]) + "\n")
        print_load_table(loads, list(range(rounds_wanted)))
        print()
        lines, verdicts, bad = path_analysis(data, loads)
        print("\n".join(lines))
        print()
        per_run.append(verdicts)
        codes.append(1 if bad else 0)
    print(f"# Kết luận hai lượt `path` (đăng ký b9, {config_name(metas[0])})\n")
    print("| hàng | lượt 1 | lượt 2 | kết luận |")
    print("|---|---|---|---|")
    final = {row: combine(per_run[0][row], per_run[1][row]) for row in PATH_ROWS}
    for row in PATH_ROWS:
        print(f"| {row} | {per_run[0][row]} | {per_run[1][row]} | {final[row]} |")
    print("\n".join(machine_block([f"PATH_VERDICT {row}={final[row]}" for row in PATH_ROWS])))
    return max(codes)


def main(argv):
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8")
    args = argv[1:]
    usage = ("dùng: parse.py <bench.log> --rounds N [--rows] | parse.py --verdict <lượt1.log> <lượt2.log> --rounds N"
             " | parse.py --verdict-one <lượt.log> --rounds N | parse.py --gauge <gauge.log> --rounds N"
             " | parse.py --path <path.log> --rounds N | parse.py --path-verdict <p1.log> <p2.log> --rounds 5;"
             " log lịch sử không có KIT_META: thêm --legacy-log NHÃN (kết quả không dùng nghiệm thu);"
             " --fix1-log chỉ cùng --legacy-log, với --path hay --path-verdict;"
             " kit của log khác kit của parser: đọc bằng parse.py của kit đã đo; --allow-kit-mismatch chỉ đọc để"
             " đối chiếu (mã 5/6, không có dòng KEY=)")
    if args.count("--allow-kit-mismatch") > 1:
        print(usage, file=sys.stderr)
        return 2
    allow_kit = "--allow-kit-mismatch" in args
    args = [a for a in args if a != "--allow-kit-mismatch"]
    legacy = None
    if "--legacy-log" in args:
        i = args.index("--legacy-log")
        label = args[i + 1] if i + 1 < len(args) else ""
        if args.count("--legacy-log") != 1 or not LEGACY_LABEL.fullmatch(label):
            print(usage, file=sys.stderr)
            return 2
        legacy = label
        args = args[:i] + args[i + 2:]
    if "--rounds" not in args:
        print(usage, file=sys.stderr)
        return 2
    i = args.index("--rounds")
    # Chữ số ASCII, viết chuẩn (b9 fix6, mục 9 của QC pathb9-fix5: `int` của Python nhận cả chữ số Unicode).
    if i + 1 >= len(args) or not ROUNDS_TEXT.fullmatch(args[i + 1]):
        print(usage, file=sys.stderr)
        return 2
    rounds_wanted = int(args[i + 1])
    rest = args[:i] + args[i + 2:]
    if rounds_wanted < 1:
        print(usage, file=sys.stderr)
        return 2
    rows = "--rows" in rest
    fix1 = "--fix1-log" in rest
    rest = [a for a in rest if a not in ("--rows", "--fix1-log")]
    if fix1 and (rest[:1] not in (["--path"], ["--path-verdict"]) or legacy is None):
        print(usage, file=sys.stderr)
        return 2
    _RUN.update(legacy=legacy, allow_kit=allow_kit, kit_mismatch=[], logs={})
    try:
        if legacy is not None:
            print(f"**LỊCH SỬ, KHÔNG CÓ METADATA** (`--legacy-log {legacy}`): log đo trước b9 fix5, không có dòng "
                  f"`KIT_META`, nên không kiểm được cấu hình (`Off`/`Auto`), cặp SHA A/B hay phiên bản kit. Kết quả dưới "
                  f"chỉ để đọc lại lịch sử, KHÔNG dùng làm bằng chứng nghiệm thu; phép đo bị ảnh hưởng phải đo lại bằng "
                  f"kit có metadata.")
            print(f"\n```text\nEVIDENCE=legacy label={legacy}\n```\n")
        code = _dispatch(rest, rounds_wanted, rows, fix1, usage)
        # Lượt lịch sử không bao giờ trả 0 (b9 fix6, mục 4 của QC pathb9-fix5): 3 = đọc xong (mã gốc 0), 4 = đọc xong
        # (mã gốc 1); 2 (lỗi dữ liệu, sai cách dùng) giữ nguyên.
        if legacy is not None and code in (0, 1):
            code += LEGACY_EXIT
        if _RUN["kit_mismatch"]:
            # b9 fix6, mục 5 của QC pathb9-fix5: kết quả của một parser khác kit đã đo ghi rõ ở cuối đầu ra. b9 fix7 (mục
            # 1 của QC pathb9-fix6 r2): như lượt lịch sử, không bao giờ trả 0: 5 = đọc xong (mã gốc 0), 6 = đọc xong (mã
            # gốc 1); 2 giữ nguyên. Dòng máy đọc đã thành `KIT-MISMATCH ...` (`machine_block`).
            if code in (0, 1):
                code += KIT_MISMATCH_EXIT
            logs = ", ".join(f"{p} kit {k}" for p, k in _RUN["kit_mismatch"])
            print(f"\n**KIT KHÁC** (`--allow-kit-mismatch`): parser này (kit `{own_kit_hash()}`) không phải parser của "
                  f"kit đã đo ({logs}). Kết quả trên KHÔNG phải kết luận của kit đã đo; chỉ để đối chiếu. Kết luận "
                  f"nghiệm thu: đọc lại bằng parse.py của kit đã đo.")
            print("\n```text\n" + "\n".join(f"EVIDENCE=kit-mismatch parser={own_kit_hash()} log={k}"
                                            for _, k in _RUN["kit_mismatch"]) + "\n```")
        return code
    finally:
        _RUN.update(legacy=None, allow_kit=False, kit_mismatch=[], logs=None)


def _dispatch(rest, rounds_wanted, rows, fix1, usage):
    """Gọi chế độ theo đối số (đã bỏ `--rounds`, `--rows`, `--fix1-log`, `--legacy-log`); lỗi ⇒ PARSE_ERROR, mã 2."""
    try:
        if rest[:1] == ["--verdict"]:
            if len(rest) != 1 + RUNS:
                print(usage, file=sys.stderr)
                return 2
            return verdict_report(rest[1:], rounds_wanted)
        if rest[:1] == ["--gauge"]:
            if len(rest) != 2:
                print(usage, file=sys.stderr)
                return 2
            return gauge_report(rest[1], rounds_wanted)
        if rest[:1] == ["--verdict-one"]:
            if len(rest) != 2:
                print(usage, file=sys.stderr)
                return 2
            return verdict_one_report(rest[1], rounds_wanted)
        if rest[:1] == ["--path"]:
            if len(rest) != 2:
                print(usage, file=sys.stderr)
                return 2
            return path_report(rest[1], rounds_wanted, fix1=fix1)
        if rest[:1] == ["--path-verdict"]:
            if len(rest) != 1 + RUNS:
                print(usage, file=sys.stderr)
                return 2
            return path_verdict_report(rest[1:], rounds_wanted, fix1=fix1)
        if len(rest) != 1 or rest[0].startswith("--"):
            print(usage, file=sys.stderr)
            return 2
        return report(rest[0], rounds_wanted, rows)[0]
    except DataError as e:
        print(f"PARSE_ERROR {e}", file=sys.stderr)
        print(f"PARSE_ERROR {e}")
        return 2
    except Exception as e:  # noqa: BLE001 - lỗi ngoài dự kiến cũng không được thành mã 0/1 (cam kết mã 2 ở đầu tệp)
        import traceback
        traceback.print_exc()
        print(f"PARSE_ERROR lỗi nội bộ khi đọc log: {type(e).__name__}: {e}", file=sys.stderr)
        print(f"PARSE_ERROR lỗi nội bộ khi đọc log: {type(e).__name__}: {e}")
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
