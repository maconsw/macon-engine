//! Khảo sát ISSUE-162 (tạm, không thuộc crate): các biến thể của lưới tô. `apply.py` chép tệp này thành
//! `src/graphics/path/survey162.rs` trong một BẢN CHÉP của cây.

use super::*;

/// Áp bộ lọc I-P8 hiện có.
pub(crate) fn filter(mesh: &mut Mesh) {
    drop_folded_triangles(mesh);
}

fn run(path: &lyon::path::Path, rule: FillRule, tol: f32) -> Option<Mesh> {
    let rule = match rule {
        FillRule::NonZero => lyon::path::FillRule::NonZero,
        FillRule::EvenOdd => lyon::path::FillRule::EvenOdd,
    };
    let mut out = MeshLimits::DEFAULT.collector();
    lyon::FillTessellator::new()
        .tessellate_path(
            path,
            &lyon::FillOptions::tolerance(tol).with_fill_rule(rule),
            &mut out,
        )
        .ok()?;
    out.finish().ok()
}

/// Lưới lyon chưa lọc.
pub(crate) fn raw(p: &Path, rule: FillRule, scale: f32, tol: f32) -> Option<Mesh> {
    run(&p.prepare(scale, tol).ok()?.path, rule, tol)
}

fn node(v: f32) -> f32 {
    ((f64::from(v) * SNAP_NODES).round_ties_even() / SNAP_NODES) as f32
}

/// Phương án đã loại: làm phẳng, làm tròn điểm về nút snap, rồi lyon (chưa lọc).
pub(crate) fn snapped_input(p: &Path, rule: FillRule, scale: f32, tol: f32) -> Option<Mesh> {
    let prepared = p.prepare(scale, tol).ok()?;
    let mut b = lyon::path::Path::builder();
    for e in prepared.path.iter().flattened(tol) {
        match e {
            PathEvent::Begin { at } => {
                b.begin(point(node(at.x), node(at.y)));
            }
            PathEvent::Line { to, .. } => {
                b.line_to(point(node(to.x), node(to.y)));
            }
            PathEvent::End { close, .. } => b.end(close),
            _ => unreachable!(),
        }
    }
    run(&b.build(), rule, tol)
}

/// Phương án A: biên (cạnh có hướng, triệt tiêu cạnh trong) của lưới sau snap, tô lại NonZero (chưa lọc).
pub(crate) fn refill(mesh: &Mesh, tol: f32) -> Option<Mesh> {
    use std::collections::BTreeMap;
    type N = (i64, i64);
    let at = |i: u32| -> N {
        let p = mesh.positions[i as usize];
        let s = |v: f32| (f64::from(v) * SNAP_NODES).round_ties_even() as i64;
        (s(p[0]), s(p[1]))
    };
    let mut net = BTreeMap::<(N, N), i64>::new();
    for t in mesh.indices.as_chunks::<3>().0 {
        for k in 0..3 {
            let (a, b) = (at(t[k]), at(t[(k + 1) % 3]));
            if a < b {
                *net.entry((a, b)).or_default() += 1;
            } else if b < a {
                *net.entry((b, a)).or_default() -= 1;
            }
        }
    }
    let mut out = BTreeMap::<N, Vec<N>>::new();
    for ((a, b), n) in net {
        for _ in 0..n.abs() {
            if n > 0 {
                out.entry(a).or_default().push(b);
            } else {
                out.entry(b).or_default().push(a);
            }
        }
    }
    let pt = |n: N| {
        point(
            (n.0 as f64 / SNAP_NODES) as f32,
            (n.1 as f64 / SNAP_NODES) as f32,
        )
    };
    let mut b = lyon::path::Path::builder();
    while let Some((&start, _)) = out.iter().find(|(_, v)| !v.is_empty()) {
        b.begin(pt(start));
        let mut cur = start;
        loop {
            let next = out.get_mut(&cur).and_then(Vec::pop).expect("biên khép kín");
            if next == start {
                break;
            }
            b.line_to(pt(next));
            cur = next;
        }
        b.end(true);
        out.retain(|_, v| !v.is_empty());
    }
    run(&b.build(), FillRule::NonZero, tol)
}
