//! Hàn đỉnh chữ T của path tô vượt trần (issue #482): đỉnh của đa giác này nằm giữa cạnh của đa giác kia, như tường gạch
//! so le. Snap về nút 1/256 px dời cạnh dài khác với hai cạnh ngắn ở phía bên kia, nên hai đa giác hở hay lẹm nhau tới một
//! nút. Chèn đỉnh đó vào cạnh dài thì hai phía có đúng cùng các cạnh, và mỗi đa giác tô riêng được mà không hở, không phủ hai lần.
//!
//! Vì sao đúng: xét hai đa giác lồi không lẹm nhau quá [`MAX_WELD`]. Mỗi đỉnh của bên này so với mỗi cạnh của bên kia thì hoặc
//! là một đỉnh của cạnh đó (sau khi chèn), hoặc cách cạnh hơn [`CLEARANCE`]; khoảng ở giữa thì bỏ cuộc. Chèn và snap dời mỗi
//! điểm chưa tới 1,3 nút, nên không đỉnh nào vượt qua cạnh nào: hai đa giác vẫn rời nhau sau snap. Ngoại lệ là hình mảnh hay
//! nhọn cỡ một nút có hơn hai đỉnh chạm cùng một cạnh: cạnh đó đi theo cả những đỉnh ở phía xa của hình, nên lấn vào hình.
//! Gặp hình như vậy cũng bỏ cuộc.

use lyon_tessellation::math::{Point, point};

use super::{MAX_SEPARATION_EDGES, MAX_WELD, Mesh, Piece, SNAP_NODES, cross, snap_node};

/// Khoảng cách (pixel vật lý) mà một đỉnh không phải chỗ chạm phải cách mọi cạnh của đa giác kia: 4 nút snap.
const CLEARANCE: f64 = 4.0 / SNAP_NODES;
/// Hai hộp bao đã snap cách nhau hơn chừng này nút thì hai hình cách nhau hơn [`CLEARANCE`].
pub(super) const SLACK_NODES: i64 = 5;

/// Một đa giác lồi của path.
#[derive(Clone, Copy)]
pub(super) struct Convex<'a> {
    /// Chỉ số của đường con.
    pub(super) contour: usize,
    pub(super) edges: &'a [Piece],
    /// [`super::convex_turn`], khác 0.
    pub(super) turn: i128,
}

/// Một đỉnh phải chèn vào cạnh `edge` của đường con `contour`.
pub(super) struct Tee {
    pub(super) contour: usize,
    edge: usize,
    /// Vị trí dọc cạnh, tính từ đầu cạnh (pixel).
    along: f64,
    at: Point,
}

fn minus(a: Point, b: Point) -> [f64; 2] {
    [
        f64::from(a.x) - f64::from(b.x),
        f64::from(a.y) - f64::from(b.y),
    ]
}

/// Đường thẳng chứa một cạnh, pháp tuyến đơn vị hướng ra ngoài đa giác.
struct Line {
    through: Point,
    normal: [f64; 2],
}

impl Line {
    fn height(&self, v: Point) -> f64 {
        let d = minus(v, self.through);
        d[0] * self.normal[0] + d[1] * self.normal[1]
    }
}

/// Đường thẳng chứa một cạnh của `own` mà cả `other` nằm ngoài nó, lẹm vào không quá [`MAX_WELD`].
fn line_between(own: Convex, other: Convex, tests: &mut u64) -> Option<Line> {
    own.edges.iter().find_map(|edge| {
        let d = minus(edge.end, edge.start);
        let length = d[0].hypot(d[1]);
        if length == 0.0 {
            return None;
        }
        let out = own.turn as f64 / length;
        let line = Line {
            through: edge.start,
            normal: [d[1] * out, -d[0] * out],
        };
        let outside = other.edges.iter().all(|e| {
            *tests += 1;
            line.height(e.start) >= -MAX_WELD
        });
        outside.then_some(line)
    })
}

/// Hai đa giác lồi có tô riêng được không, sau khi chèn các đỉnh chữ T ghi thêm vào `tees`. `false` khi chúng chồng nhau, hay
/// khi một đỉnh ở gần cạnh hay gần đỉnh của bên kia mà không phải chỗ chạm, hay khi hơn hai đỉnh của một hình chạm cùng một cạnh
/// (kể cả ở đầu cạnh). Cộng số phép so vào `tests`.
pub(super) fn join(a: Convex, b: Convex, tees: &mut Vec<Tee>, tests: &mut u64) -> bool {
    let (line, far) = if let Some(line) = line_between(a, b, tests) {
        (line, b)
    } else if let Some(line) = line_between(b, a, tests) {
        (line, a)
    } else {
        return false;
    };
    let near = |v: Point| line.height(v).abs() <= 2.0 * CLEARANCE;
    if !far.edges.iter().any(|e| near(e.start)) {
        return true;
    }
    for (own, other) in [(a, b), (b, a)] {
        // Số đỉnh của `other` chạm mỗi cạnh của `own`.
        let mut touching = [0_u8; MAX_SEPARATION_EDGES];
        for v in other.edges.iter().map(|e| e.start).filter(|&v| near(v)) {
            *tests += own.edges.len() as u64;
            if let Some(k) = own.edges.iter().position(|e| e.start == v) {
                let before = k.checked_sub(1).unwrap_or(own.edges.len() - 1);
                touching[k] += 1;
                touching[before] += 1;
                continue;
            }
            for (k, edge) in own.edges.iter().enumerate() {
                *tests += 1;
                let (d, to) = (minus(edge.end, edge.start), minus(v, edge.start));
                let length = d[0].hypot(d[1]);
                if length == 0.0 {
                    return false;
                }
                let along = (d[0] * to[0] + d[1] * to[1]) / length;
                let off = (d[0] * to[1] - d[1] * to[0]).abs() / length;
                if off > CLEARANCE || along < -CLEARANCE || along > length + CLEARANCE {
                    continue;
                }
                if off > MAX_WELD || along <= CLEARANCE || along >= length - CLEARANCE {
                    return false;
                }
                tees.push(Tee {
                    contour: own.contour,
                    edge: k,
                    along,
                    at: v,
                });
                touching[k] += 1;
            }
        }
        if touching.iter().any(|&count| count > 2) {
            return false;
        }
    }
    true
}

/// Xếp `tees` theo đường con, rồi theo thứ tự đi dọc biên của nó.
pub(super) fn sort(tees: &mut [Tee]) {
    tees.sort_unstable_by(|a, b| {
        (a.contour, a.edge)
            .cmp(&(b.contour, b.edge))
            .then(a.along.total_cmp(&b.along))
    });
}

impl Mesh {
    /// Thêm đa giác lồi `shape` đã chèn `tees` (các đỉnh của riêng nó, đã [`sort`]). Cạnh có đỉnh chèn có thể lõm tới một nút
    /// nên quạt đi từ tâm. `false` khi sau snap có tam giác không cùng hướng với đa giác (quá mảnh): khi đó không thêm gì.
    pub(super) fn fan_with_tees(&mut self, shape: Convex, tees: &[Tee]) -> bool {
        let mut ring: Vec<Point> = Vec::with_capacity(shape.edges.len() + tees.len());
        let mut rest = tees.iter().peekable();
        let mut sum = [0.0; 2];
        for (k, edge) in shape.edges.iter().enumerate() {
            ring.push(edge.start);
            sum = [
                sum[0] + f64::from(edge.start.x),
                sum[1] + f64::from(edge.start.y),
            ];
            while let Some(tee) = rest.next_if(|tee| tee.edge == k) {
                // Đỉnh chung của hai hình bên kia được ghi hai lần.
                if ring.last() != Some(&tee.at) {
                    ring.push(tee.at);
                }
            }
        }
        let count = shape.edges.len() as f64;
        let centre = point((sum[0] / count) as f32, (sum[1] / count) as f32);
        let node = |v: Point| [snap_node(v.x), snap_node(v.y)];
        let n = ring.len();
        let faces_out = (0..n).all(|k| {
            let (p, q) = (node(ring[k]), node(ring[(k + 1) % n]));
            cross(node(centre), p, q).signum() == shape.turn
        });
        if !faces_out {
            return false;
        }
        let base = self.positions.len() as u32;
        self.positions.push(centre.to_array());
        self.positions.extend(ring.iter().map(|v| v.to_array()));
        for k in 0..n as u32 {
            let next = (k + 1) % n as u32;
            let (b, c) = if shape.turn > 0 { (next, k) } else { (k, next) };
            self.indices.extend([base, base + 1 + b, base + 1 + c]);
        }
        true
    }
}
