"""Test của `session.sh` (cả buổi đo bằng một lệnh; tài liệu `changes/WP-PATH-perf-rtx.md` mục 3.5).

`SessionTest`: GIẢ LẬP. `python`, `git`, `sleep` và gpu-run.sh đều là script giả ghi lại lời gọi, không bước thật nào của bộ
công cụ chạy.

- Đúng thứ tự và đúng đối số của mọi bước; lời gọi thứ k lỗi (mọi k) ⇒ dừng ngay, mã khác 0. Bước 0-6 in ĐẠT hay KHÔNG ĐẠT.
- Mỗi tiêu chí của bước 1-5: đầu ra sai ở đúng tiêu chí đó ⇒ KHÔNG ĐẠT ở đúng bước đó, không bước nào sau nó chạy.
- Khoá của lượt khác (có từ trước, lấy trước lượt giả nền, hay thay khoá ngay trước khi xoá) còn nguyên. Mọi đường ra, kể cả
  tín hiệu ở lời gọi của bước 2-5, P1, lúc nghỉ và P2: tệp thử, cờ `skip-worktree` và lượt giả nền không còn.
- gpu-run.sh thoát 0 mà `GPU_EXIT` khác 0, hay không có log ⇒ dừng; `GPU_EXIT=0` mà gpu-run.sh dọn dẹp lỗi ⇒ chạy tiếp.
- P2 đo đúng tệp chạy của P1 (chỉ một lần build; mỗi lần build giả ra một tệp khác, như link.exe); `target-gpu` không còn trên mọi
  đường ra. Đối số, cây, chỗ trống hay gpu-run.sh sai ⇒ mã 2, chưa chạy gì.

`RealStepsTest`: bước 0-5 với `run.py`, `parse.py`, `sysquery.py`, `git`, `ps` THẬT trong một repo tạm; chỉ gpu-run.sh, `rustc`,
`cargo` là giả.

Chạy từ gốc repo: python3 -m unittest discover -s changes/WP-PATH-perf-rtx -p "test_*.py"
"""

import glob
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(HERE, "session.sh")
BASH = shutil.which("bash")
KIT = "changes/WP-PATH-perf-rtx"
PROBE = "crates/macon-engine/src/zz_rtx_probe.rs"
FOREIGN = "gpu-other 00:00:00 pid=1\n"
UNFLAG = "git update-index --no-skip-worktree Cargo.lock"
# Số thứ tự lời gọi cuối của mỗi bước kiểm (`SessionTest.expected`).
LAST = [2, 3, 5, 10, 18, 23, 25]

# Ghi `<tên> <đối số>`; lời gọi thứ FAIL_N thoát FAIL_CODE mà không làm gì, thứ HANG_N treo. Còn lại in đầu ra đúng của bước,
# qua `sed "$EDIT"` để test làm sai một tiêu chí. `sleep 1` (vòng chờ của bước 5) không được ghi.
STUB = r"""#!/bin/bash
me="${0##*/} $*"
[ "$me" != "sleep 1" ] || exec "$REAL_SLEEP" 0.05
case "$me" in
  # Lượt giả nền đang giữ khoá: chờ nó tới lúc chạy tiến trình giả, để thứ tự lời gọi tất định.
  *"sysquery.py fake") while grep -q -- "-watch " "$LOCK" 2>/dev/null && [ ! -e "$RUNNING" ]; do "$REAL_SLEEP" 0.02; done ;;
esac
echo "$me" >> "$CALLS"
n=$(wc -l < "$CALLS")
[ "$n" -ne "${FAIL_N:-0}" ] || exit "${FAIL_CODE:-3}"
out=${!#}
tag=${MACON_GPU_LOCK_TAG:-}
if [ "$n" -eq "${HANG_N:-0}" ]; then
  case "$me" in *"measure --run "*) mkdir -p target-gpu && : > target-gpu/partial ;; esac
  : > "$HUNG"
  [ -n "$tag" ] || exec "$REAL_SLEEP" 60
  # Trong gpu-run.sh: như driver thật, chỉ dừng khi mất khoá.
  while [ "$(cat "$LOCK" 2>/dev/null)" = "$tag" ]; do "$REAL_SLEEP" 0.02; done
  exit 10
fi
name=${tag%% *} name=${name#gpu-}
say() { printf '%s\n' "$@" | sed -e "${EDIT:-}"; }
ids="LOCK_STATUS os_pid=7 ps_pid=8 me=8"
refuse() {
  mkdir -p "$out"
  [ -z "${LEAK:-}" ] || touch "$out/x.log"
  say "RTX_STOP code=8 reason=x" "lỗi: trước build: cây làm việc không sạch: $1"
  exit 8
}
case "$me" in
  "git status"*) printf '%s' "${DIRTY:-}" ;;
  "git rev-parse HEAD") echo aaaa ;;
  "git rev-parse HEAD^{tree}") echo bbbb ;;
  "git update-index --skip-worktree Cargo.lock") touch "$FLAG" ;;
  "git update-index --no-skip-worktree Cargo.lock") rm -f "$FLAG" ;;
  "git ls-files -v Cargo.lock") if [ -e "$FLAG" ]; then echo "S Cargo.lock"; else echo "${CARGO_LOCK:-H Cargo.lock}"; fi ;;
  *"run.py lock-status")
    if [ "$name" = x ]; then
      say "$ids" "LOCK_STATUS chain pid=8 cmd='python run.py *'" "LOCK_STATUS code=absent text=không thấy"
      exit 2
    fi
    say "$ids" "LOCK_STATUS chain pid=8 cmd='python run.py *'" "LOCK_STATUS chain pid=6 cmd='bash gpu-run.sh * $name python run.py * *'" \
      "LOCK_STATUS chain pid=5 cmd='bash session.sh * * gpu-run.sh *'" "LOCK_STATUS code=ok" ;;
  *"/fake")
    mkdir -p "$out"
    t=${tag//-/%2D} t=${t// /%20} t=${t//=/%3D}
    say "RTX_META meta=1 head=aaaa tree=bbbb tree_clean=1 workload=w rustc=r cargo=c lock_tag=$t started=x" \
      "LOCK_CHECK phase=start tag=t" "LOCK_CHECK phase=round"{0..4}" tag=t" "LOCK_CHECK phase=end tag=t" \
      "RTX_END status=ok ended=x" > "$out/rtx-P1.log" ;;
  *"/dirty"|*"/dirty-gauge") [ ! -e "$PROBE" ] || refuse "?? $PROBE" ;;
  *"/flag") [ ! -e "$FLAG" ] || refuse "SW Cargo.lock" ;;
  *"--fake-sleep 30 "*)
    touch "$RUNNING"
    while [ "$(cat "$LOCK" 2>/dev/null)" = "$tag" ]; do "$REAL_SLEEP" 0.02; done
    "$REAL_SLEEP" "${SLOW:-0}"
    rm "$RUNNING"
    say "RTX_STOP code=10 reason=x" "lỗi: khoá mất: khoá 'x' sai ở điểm kiểm during_adapter [lock:absent]: không thấy khoá"
    exit 10 ;;
  *"sysquery.py fake")
    if [ -e "$RUNNING" ]; then
      echo "LEFTOVER_ALL found mark=fake_frame_report.py left=1 unclear=0 total=9"
      [ -z "${STEAL:-}" ] || printf '%s' "$STEAL" > "$LOCK"
      exit 1
    fi
    say "LEFTOVER_ALL none mark=fake_frame_report.py left=0 unclear=0 total=9 unreadable=0" ;;
  *"measure --run "*)
    echo "${name##*-} ${WGPU_BACKEND:-unset}" >> "$BACKENDS"
    exe=target-gpu/release/examples/frame_report.exe
    if [ ! -e "$exe" ]; then
      mkdir -p "${exe%/*}"
      echo "build $n" | tee "$exe" >> "$BUILDS"
    fi
    sha=$(sha256sum < "$exe") run=${me#*--run }
    mkdir -p "$out"
    echo "RTX_META meta=1 workload=w bin=${sha%% *} host=h" > "$out/rtx-${run%% *}.log" ;;
  "sleep 300") [ -z "${TAMPER:-}" ] || echo x >> target-gpu/release/examples/frame_report.exe ;;
  *"parse.py --verdict "*)
    [ "$(cat "$4")" = "$(cat "$3")" ] || { echo "bin khác giữa hai lượt [meta.pair]"; exit 1; } ;;
  *--allow-fake*) say "FAKE VERDICT: CHỈ_DỮ_LIỆU"; exit "${FAKE_CODE:-7}" ;;
  *) echo "đầu ra của lời gọi $n" ;;
esac
exit 0
"""
# Như bản thật: khoá nguyên tử, chờ khi khoá đang có, chỉ trả khoá còn là thẻ của nó; mã của lệnh chỉ nằm ở `GPU_EXIT=` của log,
# bản thân script thoát 0 (RM_FAIL: 1, như khi `rm -rf` lỗi). TAKEN: một lượt khác lấy khoá ngay trước lượt giả nền của bước 5.
GPU_RUN = r"""#!/bin/bash
export MACON_GPU_LOCK=@LOCK@
echo "gpu-run $1 $2 $4" >> "$CALLS"
n=$(wc -l < "$CALLS")
[ "$n" -ne "${FAIL_N:-0}" ] || exit 3
[ -z "${NO_LOG:-}" ] || exit 0
cd "$1" || exit 2
lock=$MACON_GPU_LOCK
case "$2" in *-watch) [ -z "${TAKEN:-}" ] || printf '%s' "$TAKEN" > "$lock" ;; esac
while true; do
  tag="gpu-$2 $(date +%H:%M:%S) pid=$$"
  if ( set -o noclobber; echo "$tag" > "$lock" ) 2>/dev/null; then break; fi
  trap 'exit 130' INT TERM
  "$REAL_SLEEP" 0.2
done
export MACON_GPU_LOCK_TAG="$tag"
release_lock() { [ "$(cat "$lock" 2>/dev/null)" = "$tag" ] && rm -f "$lock"; }
trap release_lock EXIT
trap 'exit 130' INT TERM
{ timeout "$4" bash -c "$3"; echo "GPU_EXIT=$?"; echo "== done"; } > "$LOGS/gpu-$2.log" 2>&1
release_lock
[ "${MACON_GPU_KEEP_TARGET:-}" = 1 ] || rm -rf "$1/target-gpu"
exit "${RM_FAIL:-0}"
"""
# `df -k --output=avail`: FREE_KB KiB còn trống (mặc định dư).
DF = "#!/bin/bash\necho '   Avail'\necho \"  ${FREE_KB:-99999999}\"\n"


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    os.chmod(path, 0o755)


def read(path):
    with open(path, encoding="utf-8") as f:
        return f.read()


class Base(unittest.TestCase):
    """Thư mục tạm: worktree, kết quả, log, thư mục lệnh giả đứng đầu PATH, gpu-run.sh giả và khoá của nó."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="rtx-session-")
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.wt, self.results, self.logs, self.bin = (os.path.join(self.tmp, x) for x in ("wt", "results", "logs", "bin"))
        for d in (self.wt, self.logs, self.bin):
            os.makedirs(d)
        self.lock, self.calls, self.running, self.flag, self.hung, self.builds = (
            os.path.join(self.tmp, x) for x in ("gpu.lock", "calls", "running", "flag", "hung", "builds"))
        self.target = os.path.join(self.wt, "target-gpu")
        self.probe = os.path.join(self.wt, PROBE)
        self.gpu_run = os.path.join(self.tmp, "gpu-run.sh")
        write(self.gpu_run, GPU_RUN.replace("@LOCK@", self.lock))
        self.env = {**os.environ, "PATH": self.bin + os.pathsep + os.environ["PATH"], "CALLS": self.calls, "LOGS": self.logs,
                    "LOCK": self.lock, "RUNNING": self.running, "FLAG": self.flag, "HUNG": self.hung, "BUILDS": self.builds, "PROBE": PROBE,
                    "BACKENDS": os.path.join(self.tmp, "backends"),
                    "REAL_SLEEP": shutil.which("sleep")}


@unittest.skipUnless(BASH and sys.platform != "win32", "cần bash trên POSIX")
class SessionTest(Base):
    def setUp(self):
        super().setUp()
        write(os.path.join(self.wt, KIT, "run.py"), "")
        os.makedirs(os.path.dirname(self.probe))
        for name in ("python", "git", "sleep"):
            write(os.path.join(self.bin, name), STUB)
        write(os.path.join(self.bin, "df"), DF)

    def session(self, *args, lock=None, script=SCRIPT, stop=None, **env):
        """`(mã, đầu ra, các lời gọi)`; mỗi lần một thư mục kết quả và log mới, giờ của buổi thay bằng `STAMP`. `lock`: nội
        dung khoá có từ trước. `stop`: tín hiệu gửi cả nhóm tiến trình khi lời gọi HANG_N đã treo. Sau buổi, mọi thứ script
        tạo đều đã được hoàn tác."""
        for d in (self.results, self.logs):
            shutil.rmtree(d, True)
        os.makedirs(self.logs)
        for f in (self.lock, self.hung, self.builds):
            if os.path.exists(f):
                os.remove(f)
        if lock:
            write(self.lock, lock)
        write(self.calls, "")
        args = args or (self.wt, self.results, self.gpu_run, self.logs)
        # Tín hiệu bị bỏ qua lúc bash khởi động thì bash không bẫy được: đặt lại mặc định, không phụ thuộc cách chạy test.
        p = subprocess.Popen([BASH, script, *args], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                             encoding="utf-8", env={**self.env, **env}, start_new_session=True,
                             preexec_fn=lambda: [signal.signal(x, signal.SIG_DFL) for x in (signal.SIGINT, signal.SIGHUP)])
        try:
            if stop:
                deadline = time.monotonic() + 60
                while not os.path.exists(self.hung) and p.poll() is None and time.monotonic() < deadline:
                    time.sleep(0.02)
                if p.poll() is None:
                    os.killpg(p.pid, stop)
            text, _ = p.communicate(timeout=120)
        except BaseException:
            os.killpg(p.pid, signal.SIGKILL)
            p.communicate()
            raise
        # SIGHUP dừng ngay cả gpu-run.sh (nó trả khoá lúc thoát); driver thấy khoá mất rồi tự dừng, không ai chờ nó.
        deadline = time.monotonic() + (10 if stop == signal.SIGHUP else 0)
        while os.path.exists(self.running) and time.monotonic() < deadline:
            time.sleep(0.02)
        for left in (self.probe, self.flag, self.running, self.target):
            self.assertFalse(os.path.exists(left), f"còn {left}\n{text}")
        self.assertIn(read(self.lock) if os.path.exists(self.lock) else None, (None, FOREIGN), text)
        return p.returncode, text, re.sub(r"[0-9]{8}-[0-9]{6}", "STAMP", read(self.calls)).splitlines()

    def expected(self):
        out = f"{self.results}/pathb9-rtx-STAMP"
        real, tree = f"{out}/real", f"--tree-check {out}/tree-check.txt"
        run, fake_left = f"python {KIT}/run.py", f"python {KIT}/sysquery.py fake"

        def gpu(name, limit):
            return f"gpu-run {self.wt} pathb9-rtx-STAMP-{name} {limit}"

        return [
            "git status --porcelain --untracked-files=all", "git rev-parse HEAD",
            f"{run} lock-status",
            gpu("lockcheck", 300), f"{run} lock-status",
            gpu("fake", 900), f"{run} measure --fake --fake-sleep 1 --repo . --run P1 --out {out}/fake",
            "git rev-parse HEAD", "git rev-parse HEAD^{tree}", f"python {KIT}/parse.py --allow-fake --run {out}/fake/rtx-P1.log",
            f"{run} measure --fake --repo . --run P1 --out {out}/dirty", f"{run} gauge --out {out}/dirty-gauge",
            "git ls-files -v Cargo.lock", "git update-index --skip-worktree Cargo.lock",
            f"{run} measure --fake --repo . --run P1 --out {out}/flag", UNFLAG,
            "git ls-files -v Cargo.lock", "git status --porcelain --untracked-files=all",
            fake_left, gpu("watch", 900), f"{run} measure --fake --fake-sleep 30 --run P1 --out {out}/watch", fake_left, fake_left,
            f"python -c import sys; sys.path.insert(0, '{KIT}'); import test_proctree as t; sys.exit(t.manual_tree_check())",
            f"python {KIT}/sysquery.py tree",
            f"{run} gauge --out {real}", f"python {KIT}/parse.py --gauge {real}/rtx-gauge.log {tree}",
            gpu("p1", 5400), f"{run} measure --run P1 --out {real}",
            f"python {KIT}/parse.py --run {real}/rtx-P1.log {tree}",
            "sleep 300",
            gpu("p2", 5400), f"{run} measure --run P2 --out {real}",
            f"python {KIT}/parse.py --run {real}/rtx-P2.log {tree}",
            f"python {KIT}/parse.py --verdict {real}/rtx-P1.log {real}/rtx-P2.log --gauge {real}/rtx-gauge.log {tree}"]

    def assert_stopped_in(self, step, result):
        """Buổi đo dừng, mã 1, ở bước kiểm `step`: các bước trước ĐẠT, bước này KHÔNG ĐẠT, không lời gọi nào của bước sau."""
        code, text, calls = result
        self.assertEqual(code, 1, text)
        self.assertEqual(re.findall(r"(?m)^ĐẠT bước ([0-9])$", text), [str(k) for k in range(step)], text)
        self.assertEqual(re.findall(r"(?m)^KHÔNG ĐẠT bước ([0-9])$", text), [str(step)], text)
        self.assertIn("DỪNG: ", text)
        self.assertNotIn("XONG", text)
        self.assertLessEqual(len([c for c in calls if c != UNFLAG]), LAST[step], calls)

    def test_syntax(self):
        p = subprocess.run([BASH, "-n", SCRIPT], capture_output=True, text=True, timeout=60)
        self.assertEqual((p.returncode, p.stderr), (0, ""))

    def test_steps_run_in_order(self):
        code, text, calls = self.session()
        self.assertEqual(code, 0, text)
        self.assertEqual(calls, self.expected())
        self.assertEqual(re.findall(r"(?m)^ĐẠT bước ([0-9])$", text), list("0123456"))
        self.assertNotIn("KHÔNG ĐẠT", text)
        [name] = os.listdir(self.results)
        self.assertEqual(read(os.path.join(self.results, name, "tree-check.txt")),
                         "đầu ra của lời gọi 24\nđầu ra của lời gọi 25\n", "hai lệnh của bước 6 vào một tệp")
        self.assertIn("XONG", read(os.path.join(self.results, name, "session.log")))

    def test_both_runs_ask_for_vulkan(self):
        # Người gọi đặt backend khác thì script vẫn đặt đúng một tên cho cả hai lượt.
        code, text, _ = self.session(WGPU_BACKEND="dx12")
        self.assertEqual(code, 0, text)
        self.assertEqual(read(self.env["BACKENDS"]).splitlines(), ["p1 vulkan", "p2 vulkan"])

    def test_any_failure_stops_the_session(self):
        want = self.expected()
        for n in range(1, len(want) + 1):
            # 2: chỉ in ra, driver tự ghim HEAD. 22: một lần hỏi trong vòng chờ của bước 5, lỗi thì hỏi lại (test dưới).
            if n in (2, 22):
                continue
            with self.subTest(want[n - 1]):
                code, text, calls = self.session(FAIL_N=str(n))
                self.assertEqual(code, 2 if n == 1 else 1, text)
                self.assertEqual(calls[:n], want[:n])
                self.assertLessEqual(set(calls[n:]), {UNFLAG, want[21]}, "chỉ hoàn tác bước 4 hay vòng chờ của bước 5")
                self.assertIn("DỪNG: ", text)
                self.assertNotIn("XONG", text)
                self.assertEqual("KHÔNG ĐẠT bước" in text, 2 < n <= LAST[6], text)

    def test_failed_poll_is_asked_again(self):
        code, text, calls = self.session(FAIL_N="22")
        self.assertEqual((code, len(calls)), (0, len(self.expected()) + 1), text)

    def test_refusals_that_do_not_refuse_stop(self):
        # Lời gọi mà mã đúng KHÁC 0 lại thoát 0.
        for n, step in ((3, 1), (10, 3), (11, 4), (12, 4), (15, 4), (21, 5)):
            with self.subTest(n):
                self.assert_stopped_in(step, self.session(FAIL_N=str(n), FAIL_CODE="0"))

    def test_every_criterion_is_checked(self):
        cases = [(1, "s/ps_pid=8/ps_pid=None/"), (1, "/chain/d"), (1, "s/code=absent/code=no_table/"),
                 (2, "s/code=ok/code=dead/"), (2, r"s/\(gpu-run.sh \*\) pathb9-rtx-/\1 x-/"), (2, "s/-lockcheck/-lockcheck2/"),
                 (2, "/chain pid=6/p"),
                 (3, "s/tree_clean=1/tree_clean=0/"), (3, "s/ head=a/ head=b/"), (3, "s/ tree=b/ tree=a/"),
                 (3, "s/workload=w/workload=-/"), (3, "s/rustc=r/rustc=-/"), (3, "s/cargo=c/cargo=-/"),
                 (3, "s/lock_tag=gpu/lock_tag=x/"), (3, "/phase=round2/d"), (3, "s/phase=round2/phase=during_r2_0/"),
                 (3, "s/status=ok/status=failed/"), (3, "s/^FAKE/X/"),
                 (4, "s/[?][?] crates/ M crates/"), (4, "s/SW Cargo/AU Cargo/"),
                 (5, "s/RTX_STOP code=10/RTX_STOP code=5/"), (5, "s/during_adapter/post_adapter/"),
                 (5, "s/lock:absent/lock:dead/"), (5, "s/ unclear=0/ unclear=1/"), (5, "s/total=9/total=0/")]
        for step, edit in cases:
            with self.subTest(edit):
                self.assert_stopped_in(step, self.session(EDIT=edit))
        with self.subTest("ghi log dù cây bẩn"):
            self.assert_stopped_in(4, self.session(LEAK="1"))
        with self.subTest("Cargo.lock đã có cờ từ trước"):
            code, text, calls = self.session(CARGO_LOCK="S Cargo.lock")
            self.assert_stopped_in(4, (code, text, calls))
            self.assertNotIn(UNFLAG, calls, "cờ không do script đặt thì không bỏ")
        with self.subTest("lượt giả kết thúc quá muộn"):
            self.assert_stopped_in(5, self.session(SLOW="12"))

    def test_lock_code_other_is_accepted_outside_gpu_run(self):
        self.assertEqual(self.session(EDIT="s/code=absent/code=other/")[0], 0)

    def foreign_lock_problem(self, script=SCRIPT):
        """Lý do khoá của lượt khác bị đụng ở một trong ba ca, hay None."""
        short = os.path.join(self.tmp, "short.sh")
        text = read(script)
        self.assertEqual(text.count("-lt 120 ]"), 1)
        write(short, text.replace("-lt 120 ]", "-lt 2 ]"))
        for step, label, kw in ((2, "có từ trước", {"lock": FOREIGN}), (5, "lấy trước lượt nền", {"TAKEN": FOREIGN}),
                                (5, "thay ngay trước khi xoá", {"STEAL": FOREIGN})):
            result = self.session(script=short, **kw)
            if not os.path.exists(self.lock) or read(self.lock) != FOREIGN:
                return f"{label}: khoá của lượt khác không còn"
            self.assert_stopped_in(step, result)
        return None

    def test_foreign_lock_is_never_touched(self):
        self.assertIsNone(self.foreign_lock_problem())

    def test_mutants_are_caught(self):
        def mutant(old, new):
            text = read(SCRIPT)
            self.assertEqual(text.count(old), 1, old)
            path = os.path.join(self.tmp, "mutant.sh")
            write(path, text.replace(old, new))
            return path

        with self.subTest("xoá khoá không xét chủ"):
            path = mutant("    own_lock || return 1\n    rm", "    rm")
            self.assertIn("không còn", self.foreign_lock_problem(path) or "")
        with self.subTest("không hoàn tác"), self.assertRaisesRegex(AssertionError, "còn .*flag"):
            self.session(script=mutant("  trap cleanup EXIT\n", ""), FAIL_N="15")
        self.addCleanup(lambda: os.path.exists(self.flag) and os.remove(self.flag))

    def test_signals_undo_everything(self):
        want = self.expected()
        # Treo trong gpu-run.sh ở bước 2, 3; bước 4 (tệp thử, cờ); bước 5 (trước khi chạy nền, khi lượt nền giữ khoá); P1, lúc
        # nghỉ, P2 (`target-gpu` đang có). Trong gpu-run.sh, lệnh giả chỉ thoát khi mất khoá: buổi đo phải dừng ngay, không chờ hết lượt.
        for n in (5, 7, 11, 12, 15, 19, 22, 29, 31, 33):
            for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
                with self.subTest(call=want[n - 1], signal=sig.name):
                    code, text, calls = self.session(stop=sig, HANG_N=str(n))
                    self.assertNotEqual(code, 0, text)
                    self.assertEqual(calls[:n], want[:n])
                    self.assertLessEqual(set(calls[n:]), {UNFLAG})
                    self.assertFalse(os.path.exists(self.lock), "khoá của lượt nền đã được trả")

    def test_fake_report_must_exit_7_or_8(self):
        for fake, want in (("8", 0), ("0", 1), ("2", 1)):
            with self.subTest(fake):
                self.assertEqual(self.session(FAKE_CODE=fake)[0], want)

    def test_both_runs_measure_one_binary(self):
        code, text, _ = self.session()
        self.assertEqual((code, read(self.builds)), (0, "build 29\n"), text)
        text = read(SCRIPT)
        line = "  export MACON_GPU_KEEP_TARGET=1\n"
        self.assertEqual(text.count(line), 1)
        mutant = os.path.join(self.tmp, "mutant.sh")
        write(mutant, text.replace(line, ""))
        code, text, calls = self.session(script=mutant)
        self.assertEqual((code, len(calls)), (1, 31), "không giữ target-gpu: dừng trước P2\n" + text)
        write(mutant, read(mutant).replace('  same_bin "$real/rtx-P1.log"\n', ""))
        code, text, _ = self.session(script=mutant)
        self.assertEqual((code, read(self.builds)), (1, "build 29\nbuild 33\n"), text)
        self.assertIn("[meta.pair]", text)

    def test_changed_binary_stops_before_p2(self):
        code, text, calls = self.session(TAMPER="1")
        self.assertEqual((code, len(calls)), (1, 31), text)
        self.assertIn("không còn là tệp chạy của P1", text)

    def test_gpu_run_cleanup_failure_keeps_a_good_run(self):
        code, text, calls = self.session(RM_FAIL="1")
        self.assertEqual((code, calls), (0, self.expected()), text)
        self.assertEqual(len(re.findall(r"CẢNH BÁO: gpu-run.sh (?:lockcheck|fake|p1|p2) dọn dẹp lỗi", text)), 4, text)
        code, text, calls = self.session(RM_FAIL="1", FAIL_N="29")
        self.assertEqual((code, len(calls)), (1, 29), text)

    def test_bad_conditions_run_nothing(self):
        with self.subTest("thiếu chỗ trống"):
            code, text, calls = self.session(FREE_KB=str(4 * 1024 * 1024 - 1))
            self.assertEqual((code, calls), (2, []), text)
            self.assertIn("4095 MiB", text)
        with self.subTest("vừa đủ chỗ trống"):
            self.assertEqual(self.session(FREE_KB=str(4 * 1024 * 1024))[0], 0)
        with self.subTest("không đọc được chỗ trống"):
            self.assertEqual(self.session(FREE_KB="-")[::2], (2, []))
        with self.subTest("gpu-run.sh không giữ được target-gpu"):
            write(self.gpu_run, read(self.gpu_run).replace("MACON_GPU_KEEP_TARGET", "X"))
            self.assertEqual(self.session()[::2], (2, []))
            write(self.gpu_run, GPU_RUN.replace("@LOCK@", self.lock))
        with self.subTest("target-gpu có từ trước: không xoá"):
            keep = os.path.join(self.target, "x")
            write(keep, "")
            p = subprocess.run([BASH, SCRIPT, self.wt, self.results, self.gpu_run, self.logs], env=self.env, timeout=60,
                               capture_output=True)
            self.assertEqual(p.returncode, 2)
            self.assertTrue(os.path.exists(keep))

    def test_missing_gpu_log_stops(self):
        code, text, calls = self.session(NO_LOG="1")
        self.assertEqual((code, len(calls)), (1, 4), text)
        self.assertIn("không có log", text)

    def test_bad_arguments_run_nothing(self):
        good = [self.wt, self.results, self.gpu_run, self.logs]
        cases = {"thiếu đối số": good[:3], "thừa đối số": [*good, "x"], "tương đối": ["wt", *good[1:]],
                 "khoảng trắng": [good[0], self.tmp + "/a b", *good[2:]], "ký tự shell": [good[0], self.tmp + "/a;b", *good[2:]],
                 "kết quả trong worktree": [good[0], self.wt + "/out", *good[2:]],
                 "không phải gpu-run.sh": [*good[:2], self.calls, good[3]], "không có gpu-run.sh": [*good[:2], self.tmp + "/x/gpu-run.sh", good[3]],
                 "không có thư mục log": [*good[:3], self.tmp + "/khong-co"], "không phải worktree": [self.tmp + "/bin", *good[1:]]}
        for label, args in cases.items():
            with self.subTest(label):
                code, text, calls = self.session(*args)
                self.assertEqual((code, calls), (2, []), text)
                self.assertFalse(os.path.exists(self.results))

    def test_dirty_tree_runs_nothing(self):
        code, text, calls = self.session(DIRTY="?? x.rs")
        self.assertEqual((code, len(calls)), (2, 1), text)
        self.assertIn("?? x.rs", text)

    def test_gpu_run_without_a_lock_path_runs_nothing(self):
        for label, text in (("không có dòng export", GPU_RUN.replace("export MACON_GPU_LOCK=@LOCK@", "")),
                            ("hai dòng", GPU_RUN.replace("@LOCK@", "/a\nexport MACON_GPU_LOCK=/b"))):
            with self.subTest(label):
                write(self.gpu_run, text)
                code, out, calls = self.session()
                self.assertEqual((code, calls), (2, []), out)

    def test_source_touches_no_process_or_file_of_others(self):
        code = "\n".join(x for x in read(SCRIPT).splitlines() if not x.lstrip().startswith("#"))
        self.assertNotRegex(code, r"(?i)\b(pkill|killall|taskkill|mv|stash|checkout|oom)\b")
        # `kill`, `rm`: chỉ lượt gpu-run.sh đang chạy, khoá của nó (sau `own_lock`), tệp thử của bước 4 và target-gpu của buổi.
        self.assertEqual(re.findall(r"\bkill\b.*", code), ['kill "$gpu_pid"; }'])
        self.assertEqual(re.findall(r"\brm\b.*", code), [
            'rm -f -- "$lock" && return 0', 'rm -f -- "$probe" && probe=; }', 'rm -rf -- "$target" 2>/dev/null'])
        self.assertEqual(re.findall(r"(?m)^ *target=.*", code), ['target="$wt/target-gpu" # CARGO_TARGET_DIR mà gpu-run.sh đặt'])


@unittest.skipUnless(BASH and sys.platform != "win32" and shutil.which("git"), "cần bash và git trên POSIX")
class RealStepsTest(Base):
    def test_steps_0_to_5_with_the_real_kit(self):
        """Bước 0-5 thật ĐẠT; `python -c` (bước 6, có test riêng ở `test_proctree.py`) giả lỗi để dừng buổi đo ở đó."""
        for folder in (HERE, os.path.join(os.path.dirname(HERE), "WP-PATH-perf")):
            for path in glob.glob(os.path.join(folder, "*.py")):
                write(os.path.join(self.wt, "changes", os.path.basename(folder), os.path.basename(path)), read(path))
        for rel in ("Cargo.lock", "crates/macon-engine/src/lib.rs", "crates/macon-engine/examples/frame_report.rs"):
            write(os.path.join(self.wt, rel), "\n")
        write(os.path.join(self.wt, ".gitignore"), "__pycache__/\n")
        write(os.path.join(self.bin, "python"), f'#!/bin/bash\n[ "$1" != -c ] || exit 3\nexec "{sys.executable}" "$@"\n')
        for name in ("rustc", "cargo"):
            write(os.path.join(self.bin, name), f"#!/bin/bash\necho '{name} 1.0.0 (test)'\n")
        # `ps` thật, bỏ tiến trình giả của lượt test khác đang chạy trên cùng máy. Chương trình awk nằm trong tệp: để ở dòng
        # lệnh thì chính awk mang dấu `fake_frame_report.py` và bị đếm là còn sót.
        rows = os.path.join(self.tmp, "rows.awk")
        write(rows, f'!index($0, "fake_frame_report.py") || index($0, "{self.tmp}/")\n')
        write(os.path.join(self.bin, "ps"), f'#!/bin/bash\nset -o pipefail\n"{shutil.which("ps")}" "$@" | awk -f "{rows}"\n')
        self.env.update(GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1")

        def git(*args):
            return subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid", *args], cwd=self.wt,
                                  env=self.env, check=True, capture_output=True, text=True, timeout=60).stdout

        git("init", "-q")
        git("add", "-A")
        git("commit", "-qm", "t")
        p = subprocess.run([BASH, SCRIPT, self.wt, self.results, self.gpu_run, self.logs], env=self.env, timeout=600,
                           stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8")
        self.assertEqual(re.findall(r"(?m)^((?:KHÔNG )?ĐẠT bước [0-9])$", p.stdout),
                         [*(f"ĐẠT bước {k}" for k in range(6)), "KHÔNG ĐẠT bước 6"], p.stdout)
        self.assertEqual(p.returncode, 1)
        self.assertRegex(p.stdout, r"điểm kiểm during_adapter \[lock:absent\]")
        self.assertEqual(git("status", "--porcelain", "--untracked-files=all"), "")
        self.assertEqual(git("ls-files", "-v", "Cargo.lock"), "H Cargo.lock\n")
        self.assertFalse(os.path.exists(self.lock))


if __name__ == "__main__":
    unittest.main()
