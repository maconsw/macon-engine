"""Dựng cây đo NGOÀI repo cho `docs/research/beta-budgets.md` (chạy từ gốc repo, công cụ đã commit).

Dùng: python changes/BETA-BUDGETS-perf/prepare.py <texture|clip> <thư mục ra, chưa tồn tại> <A> <B>
Cây ra: `A`, `B`, `A2` (= A lần nữa, đối chứng A/A) lấy bằng `git archive`, và `kit` (công cụ). Phép dò chỉ chèn vào cây đo.
Chạy: bash <remote-check.sh> <thư mục ra> <tên có "measure"> "python3 kit/run.py <texture|clip>"
"""

import importlib.util
import io
import pathlib
import subprocess
import sys
import tarfile

HERE = pathlib.Path(__file__).resolve().parent
SRC = "crates/macon-engine/src"
REPORT = "crates/macon-engine/examples/frame_report.rs"
RESOURCE_TESTS = SRC + "/headless/resource_tests.rs"

# Đúng hai cảnh của P2 (`overhead` mức Timings, `viewports` M = 0), dựng bằng chính các hàm của `frame_report`.
CLIP_FN = """
fn run_clip_p2(args: &Args) -> Result<(), String> {
    let Some(mut r) = renderer(args.software, ProfileLevel::Timings)? else {
        return Err("thiếu adapter".into());
    };
    let mut text = text_system()?;
    let (list, size) = grid(&mut text, args.rows, args.cols, 0);
    let mut encode = Vec::new();
    for i in 0..80 {
        r.render(&list, size, 1.0, Color::BLACK, Some(&mut text))
            .map_err(|e| e.to_string())?;
        if i >= 20 {
            encode.extend(r.last_frame_stats().encode_ns);
        }
    }
    let p = Percentiles::of(encode).ok_or("không có encode_ns")?;
    println!("P2_GRID_NS={} n={}", p.p50, p.count);
    let list = viewport_scene(0);
    let mut encode = Vec::new();
    for i in 0..140 {
        r.render(&list, VIEWPORT_TARGET, 1.0, Color::rgb(0.95, 0.95, 0.95), None)
            .map_err(|e| e.to_string())?;
        if i >= 20 {
            encode.extend(r.last_frame_stats().encode_ns);
        }
    }
    let p = Percentiles::of(encode).ok_or("không có encode_ns")?;
    println!("P2_M0_NS={} n={} adapter={}", p.p50, p.count, r.adapter_name());
    Ok(())
}
"""
CLIP_ANCHOR = '        "overhead" => run_overhead(&args),\n'

AA_TEST = """
/// Đối chứng A/A của P2: hai bên đều gọi thẳng `OffscreenRenderer`.
#[test]
#[ignore = "đo, chạy tay (release)"]
fn control_texture_overhead_timing() {
    texture_overhead_control("control_texture_overhead", |_, _| {});
}
"""


def archive(commit, out):
    data = subprocess.run(["git", "archive", commit], check=True, stdout=subprocess.PIPE).stdout
    out.mkdir(parents=True)
    with tarfile.open(fileobj=io.BytesIO(data)) as tar:
        tar.extractall(out, filter="data")


def replace_once(text, old, new, where):
    if text.count(old) != 1:
        raise SystemExit(f"{where}: đoạn neo khớp {text.count(old)} chỗ: {old!r}")
    return text.replace(old, new)


def patch(path, change):
    path.write_bytes(change(path.read_bytes().decode("utf-8")).encode("utf-8"))


def add_control(text):
    """Thêm bản sao của `texture_overhead` mà bên B cũng là `direct`."""
    start = text.index("fn texture_overhead(")
    body = text[start:text.index("\n}\n", start) + 3]
    copy = replace_once(body, "fn texture_overhead(", "#[allow(unused)]\nfn texture_overhead_control(", "P2")
    for n in (1, 2):
        copy = replace_once(copy, f"let b{n} = through(&mut resources);", f"let b{n} = direct(&mut resources);", "P2")
    return text + "\n" + copy + AA_TEST


def add_p7(tree):
    spec = importlib.util.spec_from_file_location("probe", HERE.parent / "WP-CLIP-perf/probe.py")
    probe = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(probe)
    has_shape = "shape: ClipShapeId" in (tree / SRC / "damage.rs").read_bytes().decode("utf-8")
    body = probe.PROBE.replace("SHAPE", ", ClipShapeId::NONE" if has_shape else "")
    patch(tree / SRC / "damage/tests.rs", lambda t: t + body)


def main(argv):
    if len(argv) != 5 or argv[1] not in ("texture", "clip"):
        print(__doc__, file=sys.stderr)
        return 2
    mode, out = argv[1], pathlib.Path(argv[2])
    if out.exists():
        raise SystemExit(f"{out} đã tồn tại")
    sha = [subprocess.run(["git", "rev-parse", "--verify", c + "^{commit}"], check=True, capture_output=True,
                          text=True).stdout.strip() for c in (argv[3], argv[4], "HEAD")]
    for name, commit in (("A", sha[0]), ("B", sha[1]), ("A2", sha[0])):
        archive(commit, out / name)
        if mode == "clip":
            patch(out / name / REPORT, lambda t: replace_once(
                t, CLIP_ANCHOR, CLIP_ANCHOR + '        "clip-p2" => run_clip_p2(&args),\n', name) + CLIP_FN)
            add_p7(out / name)
        elif name != "B":
            patch(out / name / RESOURCE_TESTS, add_control)
    (out / "kit").mkdir()
    for f in (HERE / "run.py", HERE.parent / "WP-MSAA-perf/parse.py"):
        (out / "kit" / f.name).write_bytes(f.read_bytes())
    commits = f"mode {mode}\nA  {sha[0]}\nB  {sha[1]}\nA2 {sha[0]}\ntools {sha[2]}\n"
    (out / "kit/commits").write_bytes(commits.encode())
    print(commits)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
