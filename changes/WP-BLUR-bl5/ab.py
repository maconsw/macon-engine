"""So ảnh và bộ đếm từng byte giữa hai cây (WP-BLUR 6.3, I-B1): 82 ca `rt1_ab` và mọi khung của `offscreen::layer_tests`.

Chỉ chạy trên hai BẢN CHÉP dùng một lần: kit vá tệp tại chỗ. Lớp chưa công khai nên `tests/` không dựng được; kit ghi mỗi
khung mà test đơn vị của lớp vẽ, ở cuối `OffscreenRenderer::render_attempt`. So pixel, không đo thời gian.

- Test chỉ có ở cây mới (lớp có hiệu ứng, `effect_tests`) không có gốc để so nên bỏ, và số khung bỏ được in ra.
- Cây gốc chạy test lớp hai lượt: hai lượt phải bằng nhau, nếu không thì phép so không có nghĩa.
- `OffscreenRenderer::render` dùng đồng hồ thật còn `Rig` của test lớp dùng đồng hồ đứng yên; trộn hai đồng hồ thì ô rảnh của
  pool bị thả tuỳ lúc test chạy (`T_IDLE` 1 s) và bộ đếm `targets_created`, `reused` đổi giữa hai lượt của CÙNG một cây. Bản vá
  cho `render` dùng đồng hồ của test lớp ở cả hai cây.
- Trường thời gian đặt về 0; hai bộ đếm lớp mới của bl5 phải bằng 0 ở mọi khung được so.

Chạy: python3 ab.py <cây gốc> <cây mới> [tên test lớp; mặc định: mọi test lớp]
"""

import hashlib
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

ANCHOR = "\n        (result, work)\n    }\n"
CALL = """
        #[cfg(test)]
        ab_save(&result, work, &format!("{:#?}", self.gpu.layer_counts), &self.card.name);
"""
CLOCK = "            &Instant::now,\n"
FROZEN = """            &|| {
                #[cfg(test)]
                return *layer_tests::START;
                #[cfg(not(test))]
                return Instant::now();
            },
"""
START = "\nstatic START: LazyLock<Instant>"
SAVE = """
#[cfg(test)]
fn ab_save(result: &Result<Image, Error>, mut work: FrameWork, layers: &str, adapter: &str) {
    thread_local!(static FRAME: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
    let Some(dir) = std::env::var_os("MACON_AB_DIR").map(std::path::PathBuf::from) else {
        return;
    };
    let thread = std::thread::current();
    let test = thread.name().expect("tên test").replace("::", "-");
    let frame = FRAME.replace(FRAME.get() + 1);
    let write = |kind: &str, bytes: &[u8]| {
        std::fs::write(dir.join(format!("{test}.{frame:04}.{kind}")), bytes).expect("ghi khung");
    };
    match result {
        Ok(image) => write(&format!("{}x{}.rgba", image.width, image.height), &image.rgba),
        Err(e) => write("err", e.to_string().as_bytes()),
    }
    work.encode_ns = None;
    work.upload_ns = None;
    work.acquire_ns = None;
    work.present_ns = None;
    work.presented_at = None;
    work.gpu = None;
    work.gpu_samples_dropped = 0;
    work.gpu_passes_untimed = 0;
    write("work", format!("{work:#?}").as_bytes());
    write("layers", layers.as_bytes());
    println!("AB adapter {adapter}");
}
"""
NEW_COUNTERS = re.compile(rb"^    (effect_passes|effects_degraded): 0,\n", re.M)


def patch(tree):
    subprocess.run([sys.executable, str(tree / "changes/WP-CLIP-baseline/probe.py")], check=True)
    path = tree / "crates/macon-engine/src/offscreen.rs"
    text = path.read_text(encoding="utf-8")
    tests = path.parent / "offscreen/layer_tests.rs"
    scenes = tests.read_text(encoding="utf-8")
    if (text.count(ANCHOR), text.count(CLOCK), scenes.count(START)) != (1, 1, 1):
        sys.exit(f"{path}: mỗi neo phải xuất hiện đúng một lần")
    text = text.replace(ANCHOR, "\n" + CALL.strip("\n") + ANCHOR).replace(CLOCK, FROZEN)
    path.write_text(text + SAVE, encoding="utf-8", newline="\n")
    tests.write_text(scenes.replace(START, START.replace("static", "pub(super) static")), encoding="utf-8", newline="\n")


def cargo(tree, *args, out=None):
    env = dict(os.environ, MACON_REQUIRE_GPU="1")
    if out:
        env["MACON_AB_DIR"] = str(out)
    run = subprocess.run(["cargo", "test", "-p", "macon-engine", "--locked", *args], cwd=tree, env=env,
                         stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace")
    result = re.findall(r"^test result: .*", run.stdout, re.M)
    print(f"{tree.name}: {' '.join(args)}: {result}", flush=True)
    if run.returncode or "SKIPPED:" in run.stdout:
        sys.exit(run.stdout[-3000:])
    return set(re.findall(r"^AB adapter (.*)|^MEASURED rt1 ab adapter .*name=(.*)", run.stdout, re.M))


def build(*trees):
    """Biên dịch các cây cùng lúc, mỗi cây nửa số luồng; test GPU sau đó vẫn chạy nối tiếp."""
    jobs = max(1, int(os.environ.get("CARGO_BUILD_JOBS", os.cpu_count() or 2)) // len(trees))
    env = dict(os.environ, CARGO_BUILD_JOBS=str(jobs))
    command = ["cargo", "test", "-p", "macon-engine", "--locked", "--no-run", "--lib", "--test", "offscreen"]
    if any([run.wait() for run in [subprocess.Popen(command, cwd=tree, env=env) for tree in trees]]):
        sys.exit("cây vá không biên dịch được")


def images(tree):
    shutil.rmtree(tree / "target/tmp/rt1-ab", ignore_errors=True)
    adapters = cargo(tree, "--test", "offscreen", "rt1_ab_", "--", "--ignored", "--nocapture", "--test-threads=1")
    return table(tree / "target/tmp/rt1-ab"), adapters


def layers(tree, run, only):
    out = (tree / f"target/ab-layers-{run}").resolve()
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    adapters = cargo(tree, "--lib", f"offscreen::layer_tests::{only}", "--", "--nocapture", out=out)
    return table(out), adapters


def table(folder):
    files = {}
    for path in sorted(folder.iterdir()):
        data = path.read_bytes()
        if path.suffix == ".layers":
            data = NEW_COUNTERS.sub(b"", data)
        files[path.name] = hashlib.sha256(data).hexdigest()
    return files


def compare(what, a, b):
    """In số tệp theo loại và mọi tệp khác nhau; trả số tệp khác."""
    kinds = {}
    for name in a:
        kinds[name.rsplit(".", 1)[1]] = kinds.get(name.rsplit(".", 1)[1], 0) + 1
    wrong = [n for n in sorted(a.keys() | b.keys()) if a.get(n) != b.get(n)]
    digest = [hashlib.sha256("".join(f"{h}  {n}\n" for n, h in sorted(t.items())).encode()).hexdigest() for t in (a, b)]
    print(f"AB {what}: {len(a)} / {len(b)} tệp {kinds}, {len(set(a.values()))} sha256 khác nhau, {len(wrong)} tệp khác")
    print(f"AB {what}: sha256 của bảng {digest[0]} / {digest[1]}", flush=True)
    for name in wrong[:40]:
        print(f"AB KHÁC {name}: {a.get(name)} / {b.get(name)}")
    return len(wrong) + (not a)


def main():
    base, new = (Path(arg).resolve() for arg in sys.argv[1:3])
    only = sys.argv[3] if len(sys.argv) > 3 else ""
    for tree in (base, new):
        patch(tree)
    build(base, new)
    rt_a, ad1 = images(base)
    la, ad2 = layers(base, 1, only)
    la2, ad3 = layers(base, 2, only)
    rt_b, ad4 = images(new)
    lb, ad5 = layers(new, 1, only)
    effects = [n for n in lb if "-effect_tests-" in n]
    print(f"AB adapter: {sorted({''.join(a) for a in ad1 | ad2 | ad3 | ad4 | ad5})}")
    print(f"AB bỏ {sum(n.endswith('.layers') for n in effects)} khung của effect_tests (không có ở cây gốc)")
    bad = compare("gốc/gốc cảnh lớp", la, la2)
    bad += compare("gốc/mới rt1_ab", rt_a, rt_b)
    bad += compare("gốc/mới cảnh lớp", la, {n: h for n, h in lb.items() if n not in effects})
    print("AB_ALL_EQUAL" if not bad else f"AB_DIFF {bad}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
