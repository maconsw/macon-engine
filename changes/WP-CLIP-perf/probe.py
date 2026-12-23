"""Chèn phép dò P7 (WP-CLIP) vào `damage/tests.rs` của cây đo dùng một lần và sinh `run.sh`. KHÔNG commit kết quả.

Dùng: python3 changes/WP-CLIP-perf/probe.py <gốc cây đo> [cây khác ...]
`run.sh` chỉ sinh ở cây đầu (cây gốc A); phép dò chèn vào mọi cây.

Phép dò giống nhau ở mọi cây, trừ tham số `ClipShapeId::NONE` của `DamageTracker::enter` (chỉ có từ c1).
"""

import pathlib
import sys

PROBE = """
/// Phép đo P7 (WP-CLIP): 10.000 segment không đổi; đo `begin` + 10.000 `enter` + `finish` mỗi khung.
#[test]
fn p7_probe_damage_unchanged_segments() {
    use std::hint::black_box;
    let segments: Vec<SegmentPrimitive> = (0..10_000)
        .map(|i| {
            let mut content = DisplayList::new();
            content.push_rect(rect(0.0));
            SegmentPrimitive::new(SegmentKey(i), content)
        })
        .collect();
    let mut list = DisplayList::new();
    for segment in &segments {
        list.push_segment(segment.clone());
    }
    let mut t = DamageTracker::default();
    let mut frame = || {
        t.begin(env((100, 100)));
        let mut recorded = 0usize;
        for segment in &segments {
            if t.enter(black_box(segment), bx(0, 0, 100, 100)SHAPE) {
                t.leaf(Some(bx(0, 0, 10, 10)));
                t.leave();
                recorded += 1;
            }
        }
        (t.finish(black_box(&list), FrameEvents::default()), recorded)
    };
    assert_eq!(frame().1, 10_000);
    for _ in 0..20 {
        assert_eq!(frame().1, 0);
    }
    let mut ns: Vec<u128> = (0..301)
        .map(|_| {
            let start = std::time::Instant::now();
            let (damage, recorded) = black_box(frame());
            let elapsed = start.elapsed().as_nanos();
            assert!(recorded == 0 && damage.full.is_none() && damage.rects.is_empty());
            elapsed
        })
        .collect();
    ns.sort_unstable();
    println!("P7_NS={}", ns[ns.len() / 2]);
}
"""


# (đoạn của changes/WP-MSAA-perf/run.sh, đoạn thay); mỗi đoạn phải khớp đúng một chỗ.
RUN_PATCHES = [
    ("declare -A BIN\n", "declare -A BIN PROBE\n"),
    ('  sha256sum "${BIN[$w]}"\n',
     '  sha256sum "${BIN[$w]}"\n'
     '  (cd "$dir" && CARGO_TARGET_DIR="$top/target/$w" cargo test --release --locked -p macon-engine --lib --no-run) \\\n'
     '    > "$tmp/test-$w.log" 2>&1 || { tail -40 "$tmp/test-$w.log"; exit 3; }\n'
     '  exe=$(sed -n "s/.*Executable unittests src\\/lib\\.rs (\\(.*\\))$/\\1/p" "$tmp/test-$w.log")\n'
     '  [[ $exe == /* ]] || exe=$dir/$exe\n'
     '  [ -x "$exe" ] || { echo "TREE_CHECK_FAILED $w: no lib test binary"; tail -20 "$tmp/test-$w.log"; exit 3; }\n'
     '  PROBE[$w]=$exe\n'
     '  sha256sum "$exe"\n'),
    ('    done\n  done\n  snap done "$i"',
     '    done\n'
     '    code=0\n'
     '    timeout -k 10 "$RUN_TIMEOUT" taskset -c "$CORES" "${PROBE[$w]}" \\\n'
     '      --exact damage::tests::p7_probe_damage_unchanged_segments --nocapture >> "$tmp/bench.log" 2>&1 || code=$?\n'
     '    if [ "$code" != 0 ]; then\n'
     '      echo "RUN_FAILED round $i run $w ${count[$w]} mode p7 (exit $code)" >> "$tmp/bench.log"\n'
     '      rc=1\n'
     '      break 2\n'
     '    fi\n'
     '  done\n  snap done "$i"'),
    ('echo "RUN_DONE status=0"\n',
     'python3 changes/WP-CLIP-perf/verdict.py "$tmp/bench.log" --rounds "$ROUNDS" || exit 8\n'
     'echo "RUN_DONE status=0"\n'),
]


def make_run(root):
    """Sinh `changes/WP-CLIP-perf/run.sh` trong cây đo: `run.sh` của WP-MSAA cộng phép dò P7 và kết luận."""
    root = pathlib.Path(root)
    text = (root / "changes/WP-MSAA-perf/run.sh").read_text("utf-8")
    for old, new in RUN_PATCHES:
        if text.count(old) != 1:
            raise SystemExit(f"run.sh: đoạn vá khớp {text.count(old)} chỗ: {old!r}")
        text = text.replace(old, new)
    text = text.replace("ROUNDS=${ROUNDS:-24}", "ROUNDS=${ROUNDS:-12}")
    (root / "changes/WP-CLIP-perf/run.sh").write_bytes(text.encode("utf-8"))


def main(argv):
    if not argv[1:]:
        print(__doc__, file=sys.stderr)
        return 2
    make_run(argv[1])
    for root in argv[1:]:
        src = pathlib.Path(root) / "crates/macon-engine/src"
        tests = src / "damage/tests.rs"
        shape = ", ClipShapeId::NONE" if "shape: ClipShapeId" in (src / "damage.rs").read_text("utf-8") else ""
        text = tests.read_text("utf-8")
        if "p7_probe_damage_unchanged_segments" in text:
            print(f"{tests}: đã có phép dò", file=sys.stderr)
            return 1
        tests.write_bytes((text + PROBE.replace("SHAPE", shape)).encode("utf-8"))
        print(f"{tests}: chèn phép dò, shape = {shape!r}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
