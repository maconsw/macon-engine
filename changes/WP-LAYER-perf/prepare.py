"""Dựng cây đo NGOÀI repo cho N-1 và N-2 của WP-LAYER (đăng ký: `changes/WP-LAYER.md`, nhật ký layer-b4r).

Dùng: python changes/WP-LAYER-perf/prepare.py <n1|phases> <thư mục ra, chưa tồn tại> <nhánh> <main>
      python changes/WP-LAYER-perf/prepare.py n2 <thư mục ra, chưa tồn tại> <nhánh>   (chỉ A và A2)
Cây ra: `A` = nhánh, `B` = main, `A2` = nhánh lần nữa (đối chứng A/A); `phases` thêm `C` = nhánh không giữ `Vec` giữa các
khung (`SPARE_MAX_BYTES = 0`) và chèn mốc thời gian vào `draw_frame` của mọi cây.
Chạy: bash <remote-check.sh> <thư mục ra> <tên có "measure"> "python3 kit/run.py <n1-exe|n1-test|n2|phases>"
"""
import importlib.util
import pathlib
import shutil
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("bb_prepare", HERE.parent / "BETA-BUDGETS-perf/prepare.py")
bb = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bb)
CRATE = "crates/macon-engine"
MARK = "        crate::phase::mark();\n"
# (đoạn neo trong `draw_frame`, chèn mốc trước hay sau). Neo phải khớp đúng một chỗ ở cả hai cây.
MARKS = [
    ("        let upload_before = self.work.upload_ns.unwrap_or(0);\n", "before"),
    ("        let scene_live = retained && self.holds_scene();\n", "after"),
    ("        // 3.5: byte instance của viewport đã dựng, giữ trong `pending_instance` tới sau submit.\n", "before"),
    ("        self.work.damage_fraction = frame_damage.fraction();\n", "before"),
    ("        let root_samples = plan.root_samples();\n", "after"),
    ("        self.acct.pending_instance = self.acct.pending_instance.saturating_sub(deferred);\n", "before"),
    ("        self.text.overflowed()\n    }\n", "before"),
]


def add_marks(text):
    for anchor, where in MARKS:
        new = MARK + anchor if where == "before" else anchor + MARK
        text = bb.replace_once(text, anchor, new, "draw.rs")
    return text


def main():
    mode, out = sys.argv[1], pathlib.Path(sys.argv[2])
    if mode not in ("n1", "n2", "phases") or out.exists() or len(sys.argv) != (4 if mode == "n2" else 5):
        raise SystemExit(__doc__)
    commits = [subprocess.run(["git", "rev-parse", "--verify", c + "^{commit}"], check=True, capture_output=True,
                                 text=True).stdout.strip() for c in sys.argv[3:]]
    head = commits[0]
    trees = {"A": head} | ({} if mode == "n2" else {"B": commits[1]}) | {"A2": head} | ({"C": head} if mode == "phases" else {})
    probe = (HERE / "probe.rs").read_text(encoding="utf-8")
    if mode == "phases":
        probe = probe.replace("//PHASES ", "")
    for name, commit in trees.items():
        tree = out / name
        bb.archive(commit, tree)
        (tree / CRATE / "examples/layer_probe.rs").write_text(probe, encoding="utf-8", newline="\n")
        if mode != "phases":
            shutil.copy(HERE / "s20_measure.rs", tree / CRATE / "src/gpu/s20_measure.rs")
            bb.patch(tree / CRATE / "src/gpu/layer_plan_tests.rs",
                     lambda s: s + '#[path = "s20_measure.rs"]\nmod s20_measure;\n')
        else:
            shutil.copy(HERE / "phase.rs", tree / CRATE / "src/phase.rs")
            bb.patch(tree / CRATE / "src/lib.rs", lambda s: s + "\npub mod phase;\n")
            bb.patch(tree / CRATE / "src/gpu/draw.rs", add_marks)
        if name == "C":
            old = "pub(super) const SPARE_MAX_BYTES: usize = 256 * 1024;"
            bb.patch(tree / CRATE / "src/gpu/batch.rs",
                     lambda s: bb.replace_once(s, old, old.replace("256 * 1024", "0"), "batch.rs"))
    kit = out / "kit"
    kit.mkdir()
    shutil.copy(HERE / "run.py", kit / "run.py")
    shutil.copy(HERE.parent / "BETA-BUDGETS-perf/run.py", kit / "bb.py")
    shutil.copy(HERE.parent / "WP-MSAA-perf/parse.py", kit / "parse.py")
    commits = "".join(f"{n:2} {c}\n" for n, c in trees.items())
    (kit / "commits").write_text(commits, encoding="utf-8", newline="\n")
    print(commits + "PREPARED", mode)


if __name__ == "__main__":
    main()
