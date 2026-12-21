"""`frame_report` GIẢ cho `run.py --fake` (issue #177): cùng dòng lệnh và cùng dạng đầu ra với chế độ `path` (có
`--msaa`) và `path-gpu` của `crates/macon-engine/examples/frame_report.rs`, số giả tất định theo hạt giống, KHÔNG dùng
GPU. Chỉ để thử trọn quy trình driver → log thô → parser trên máy không có GPU (vd. home1) hay trước khi giữ khoá GPU.
Mọi log có số từ tệp này mang `fake=1` ở `RTX_META`; parser không kết luận trên chúng trừ khi có `--allow-fake`.

Biến môi trường (driver đặt từ các cờ `--fake-*`): `RTX_FAKE_ADAPTER` (tên adapter mà các bộ vẽ giả báo),
`RTX_FAKE_GPU_NS` (p50 GPU của cảnh `H3` ở `Off`, ns), `RTX_FAKE_SEED`, `RTX_FAKE_SLEEP` (giây ngủ trước khi in, mặc
định 0: để PM thấy driver dừng một tiến trình đang chạy khi khoá mất, tài liệu mục 7).

Định danh như `frame_report`: dòng `PATHG config` ghi tên adapter do bộ vẽ báo và `backend=unverified`; phần burst
(bộ vẽ riêng của `headless::run`) ghi mỗi kịch bản một dòng `PATHG burst ... adapter=unverified backend=unverified`.
"""

import os
import random
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import kitlib as K  # noqa: E402

HIT_ALL = ["base", "H1", "H2", "H3"]
HIT_PATHS = {"base": 0, "H1": 100, "H2": 1, "H3": 1}
HIT_VERTS = {"base": "0", "H1": "6400", "H2": "10000", "H3": "-"}
HIT_EXTRA_BYTES = {"base": 0, "H1": 154_400, "H2": 240_032, "H3": 621_416}
HIT_ENCODE_NS = {"base": 180_000, "H1": 260_000, "H2": 250_000, "H3": 420_000}
MISS = [("stroke1k", 1_000), ("stroke10k", 10_000), ("stroke100k", 99_999)]
BURSTS = [("B1", "1", 100, 50), ("B2", "1", 100, 6), ("B3", "2", 100, 100)]
GPU_BASE = {"blank": 30_000, "H1": 60_000, "H2": 50_000}
GPU_MODE = {"Off": 1.0, "X4": 1.3, "Auto": 1.25}
FLAG_MODE = {v: k for k, v in K.MODE_FLAG.items()}


def args_of(argv):
    a = {"command": argv[0] if argv and not argv[0].startswith("--") else "overhead", "rounds": 8, "frames": 60,
         "first": 0, "msaa": None, "adapter_only": False, "software": False}
    it = iter(argv[1:] if a["command"] != "overhead" else argv)
    for flag in it:
        if flag in ("--rounds", "--frames", "--first-round"):
            a[{"--rounds": "rounds", "--frames": "frames", "--first-round": "first"}[flag]] = int(next(it))
        elif flag == "--msaa":
            a["msaa"] = FLAG_MODE[next(it)]
        elif flag == "--adapter-only":
            a["adapter_only"] = True
        elif flag == "--software":
            a["software"] = True
        else:
            raise SystemExit(f"lỗi: đối số lạ: {flag}")
    return a


def line(prefix, section, fields):
    print(f"{prefix} {section} " + " ".join(f"{k}={v}" for k, v in fields))


def config(mode, msaa, software):
    name = os.environ.get("RTX_FAKE_ADAPTER", "FAKE NVIDIA GeForce RTX 5060 (du lieu gia)")
    line("PATHG", "config", [("mode", mode), ("msaa", msaa), ("adapter", K.enc(name)), ("backend", "unverified"),
                             ("software_flag", int(software))])
    return name


def noisy(rng, value, spread=0.03):
    return max(1, int(value * (1 + rng.uniform(-spread, spread))))


def run_path(a, rng):
    msaa = a["msaa"] or "Off"
    name = os.environ.get("RTX_FAKE_ADAPTER", "FAKE NVIDIA GeForce RTX 5060 (du lieu gia)")
    print(f"## path (WP-PATH b9): {a['frames']} khung x {a['rounds']} vòng, mức Timings, đích 1280x720 dp, "
          f"adapter {name}\n")
    if a["msaa"]:
        config("path", msaa, a["software"])
    for local in range(a["rounds"]):
        r = a["first"] + local
        for k in range(4):
            s = HIT_ALL[(k + r) % 4]
            line("PATHM", "hit", [("scene", s), ("round", r), ("paths", HIT_PATHS[s]), ("verts", HIT_VERTS[s]),
                                  ("frames", a["frames"]), ("encode_p50_ns", noisy(rng, HIT_ENCODE_NS[s])),
                                  ("upload_p50_ns", noisy(rng, 40_000)), ("render_p50_ns", noisy(rng, 2_000_000)),
                                  ("instance_bytes", 25_600 + HIT_EXTRA_BYTES[s]),
                                  ("bytes_uploaded", 25_600 + HIT_EXTRA_BYTES[s]), ("buffers", 2 if s != "base" else 1),
                                  ("batches", 1 if s == "base" else 2), ("passes", 1), ("dropped", 0)])
    for case, lines in MISS:
        rejected = case == "stroke100k"
        for local in range(a["rounds"]):
            r = a["first"] + local
            for kind in (["miss", "hit"] if r % 2 == 0 else ["hit", "miss"]):
                if rejected and local == 0:
                    print(f"# {case} {kind}: render trả lỗi: vượt ngân sách (giả)")
                enc_ns = noisy(rng, 30_000 if rejected else (lines * 135 + 20_000 if kind == "miss" else 20_000))
                bad = a["frames"] if rejected else 0
                line("PATHM", "miss", [("case", case), ("kind", kind), ("round", r), ("lines", lines),
                                       ("segments", lines + 1), ("frames", a["frames"]), ("encode_p50_ns", enc_ns),
                                       ("render_p50_ns", noisy(rng, 1_500_000)), ("errors", bad),
                                       ("budget_errors", bad), ("dropped", bad),
                                       ("instance_bytes", 0 if rejected else 12 * 3 * lines + 32)])
    for local in range(a["rounds"]):
        r = a["first"] + local
        line("PATHM", "reject", [("scenario", "B4"), ("round", r), ("paths", 10), ("frames", a["frames"]),
                                 ("encode_p50_ns", noisy(rng, 900_000)), ("render_p50_ns", noisy(rng, 1_800_000)),
                                 ("errors", a["frames"]), ("budget_errors", a["frames"]),
                                 ("dropped", 10 * a["frames"])])
    for name_, scale, paths, frames in BURSTS:
        if a["msaa"]:
            line("PATHG", "burst", [("scenario", name_), ("adapter", "unverified"), ("backend", "unverified")])
        for burst in range(a["rounds"] + 1):
            left = paths
            for f in range(1, frames + 1):
                left = 0 if f == frames else max(1, left - max(1, paths // frames))
                line("PATHM", "bframe", [("scenario", name_), ("scale", scale), ("burst", burst), ("frame", f),
                                         ("frame_ns", noisy(rng, 4_000_000)), ("encode_ns", noisy(rng, 3_500_000)),
                                         ("upload_ns", noisy(rng, 60_000)), ("deferred", left), ("dropped", 0),
                                         ("instance_bytes", 100_000), ("outcome", "Presented")])
        for burst in range(a["rounds"] + 1):
            line("PATHM", "bsum", [("scenario", name_), ("burst", burst), ("paths", paths), ("frames", frames),
                                   ("app_requested", 0)])
    print("PATHM done")


def p50(values):
    s = sorted(values)
    return s[max((50 * len(s) + 99) // 100, 1) - 1]


def run_path_gpu(a, rng):
    msaa = a["msaa"] or "Off"
    name = config("path-gpu", msaa, a["software"])
    if a["adapter_only"]:
        print("PATHG done")
        return
    print(f"## path-gpu (WP-PATH b9, GPU thật): 200 khung đo sau 5 khung khởi động mỗi cảnh, {a['rounds']} vòng, mức "
          f"GpuTimings, Msaa {msaa}, đích 1280x720 dp ở scale 1.5, adapter {name}\n")
    h3 = int(os.environ.get("RTX_FAKE_GPU_NS", "120000"))
    for local in range(a["rounds"]):
        r = a["first"] + local
        for s in K.gpu_scene_order(r):
            base = h3 if s == "H3" else GPU_BASE[s]
            centre = base * (GPU_MODE[msaa] if s != "blank" else 1.0)
            ns = [noisy(rng, centre) for _ in range(200)]
            paths = {"blank": 0, "H1": 100, "H2": 1, "H3": 1}[s]
            line("PATHG", "gpu", [("scene", s), ("msaa", msaa), ("round", r), ("width", 1920), ("height", 1080),
                                  ("scale", "1.5"), ("warmup", 5), ("frames", 200), ("samples", 200),
                                  ("warmup_excluded", 5), ("drained", 0), ("gpu_p50_ns", p50(ns)),
                                  ("gpu_min_ns", min(ns)), ("gpu_max_ns", max(ns)),
                                  ("gpu_ns", ",".join(map(str, ns))), ("cpu_p50_ns", noisy(rng, 300_000)),
                                  ("paths", paths), ("primitives", max(paths, 1)), ("batches", 1), ("passes", 1),
                                  ("instance_bytes", 64 + 1000 * paths), ("skipped_frames", 0),
                                  ("degraded_frames", 0), ("samples_dropped", 0), ("untimed_passes", 0),
                                  ("paths_dropped", 0)])
    print("PATHG done")


def main(argv):
    # Như `println!` của Rust: UTF-8 và LF cả trên Windows (stdout văn bản của Python mặc định đổi `\n` thành CRLF).
    # `RTX_FAKE_CRLF=1` (chỉ test): kết thúc dòng CRLF, để thử parser với stdout CRLF của một tiến trình con.
    sys.stdout.reconfigure(encoding="utf-8", newline="\r\n" if os.environ.get("RTX_FAKE_CRLF") == "1" else "\n")
    a = args_of(argv)
    time.sleep(float(os.environ.get("RTX_FAKE_SLEEP", "0")))
    seed = int(os.environ.get("RTX_FAKE_SEED", "1"))
    rng = random.Random(f"{seed}/{a['command']}/{a['msaa']}/{a['first']}")
    if a["command"] == "path":
        run_path(a, rng)
    elif a["command"] == "path-gpu":
        run_path_gpu(a, rng)
    else:
        print(f"lỗi: chế độ giả không có: {a['command']}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
