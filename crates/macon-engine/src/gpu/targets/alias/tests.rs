//! Test của phép gán ô (WP-LAYER-POOL pa1): so với mô hình tính thẳng từ cây (bản Rust của
//! `changes/WP-LAYER-POOL-model/pool_model.py`, thứ tự "single"), không gọi `alias.rs` hay `FramePlan` trong mô hình.

use super::*;
use crate::gpu::clip::PixelRect;
use crate::gpu::plan::{
    FramePlan, LayerIndex, Lifetimes, NodeKind, PlanEnv, PlanError, PlanPath, TreeNode,
};
use crate::gpu::targets::book::{
    FramePins, PoolState, TargetFormat, TargetKind, TargetOwner, TargetUsage,
};

const FMT: TargetFormat = TargetFormat::Output { bytes_per_pixel: 4 };
const SURFACE: (u32, u32) = (1920, 1080);
const CLEAR: [f64; 4] = [0.0; 4];

/// Sổ giả: ô `i` đang được mượn với mô tả `0[i]`.
struct Lent(Vec<TargetDesc>);

impl PoolState for Lent {
    fn lent(&self, slot: PoolSlot) -> Option<TargetDesc> {
        self.0.get(slot.0 as usize).copied()
    }
    fn persistent_desc(&self, _: TargetOwner) -> Option<TargetDesc> {
        None
    }
}

/// xorshift64* (seed cố định; không thêm dependency).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
}

/// Nút có target của cây khung; `msaa`: pass của nó vẽ qua attachment 4 mẫu cùng cỡ.
struct Node {
    size: (u32, u32),
    msaa: bool,
    children: Vec<Node>,
}

fn node(size: (u32, u32), children: Vec<Node>) -> Node {
    Node {
        size,
        msaa: false,
        children,
    }
}

/// Cây ngẫu nhiên cùng phân bố với A.1 (`rand_tree`); bộ sinh số khác Python nên từng cây không trùng.
fn random_children(rng: &mut Rng, depth: u32, budget: &mut u64) -> Vec<Node> {
    const COUNTS: [u32; 6] = [0, 1, 2, 3, 5, 8];
    const SIZES: [(u32, u32); 5] = [(600, 450), (600, 450), (256, 256), (300, 200), (128, 64)];
    let count = if depth < 4 {
        COUNTS[rng.below(6) as usize]
    } else {
        0
    };
    let mut out = Vec::new();
    for _ in 0..count {
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        let size = if rng.chance(70) {
            SIZES[rng.below(5) as usize]
        } else {
            (1 + rng.below(800) as u32, 1 + rng.below(600) as u32)
        };
        let msaa = rng.chance(15);
        out.push(Node {
            size,
            msaa,
            children: random_children(rng, depth + 1, budget),
        });
    }
    out
}

// --------------------------------------------------------------------------------------- mô hình từ cây

/// `(rộng, cao, số mẫu)`, khoá của mô hình.
type Key = (u32, u32, u32);

/// Khoảng sống tính thẳng từ cây: pass của nút theo thứ tự hậu tố; target nút sống từ pass của nó tới pass của cha,
/// attachment chỉ trong pass của nó. Trả pass của `n`.
fn model_spans(
    n: &Node,
    root: bool,
    next: &mut usize,
    out: &mut Vec<(Key, usize, usize)>,
) -> usize {
    let children: Vec<usize> = n
        .children
        .iter()
        .map(|child| model_spans(child, false, next, out))
        .collect();
    let me = *next;
    *next += 1;
    for (child, first) in n.children.iter().zip(children) {
        out.push(((child.size.0, child.size.1, 1), first, me));
    }
    if n.msaa {
        out.push(((n.size.0, n.size.1, 4), me, me));
    }
    debug_assert!(!root || n.size == SURFACE);
    me
}

fn key_bytes(key: Key) -> u64 {
    u64::from(key.0) * u64::from(key.1) * u64::from(key.2) * 4
}

/// Độ chồng lớn nhất của từng khoá, đếm ở từng pass.
fn model_overlap(spans: &[(Key, usize, usize)]) -> Vec<(Key, usize)> {
    let mut keys: Vec<Key> = spans.iter().map(|s| s.0).collect();
    keys.sort_unstable();
    keys.dedup();
    keys.into_iter()
        .map(|key| {
            let same: Vec<_> = spans.iter().filter(|s| s.0 == key).collect();
            // Độ chồng chỉ tăng ở pass dùng đầu của một khoảng.
            let most = same
                .iter()
                .map(|at| same.iter().filter(|s| s.1 <= at.1 && at.1 <= s.2).count())
                .max()
                .unwrap_or(0);
            (key, most)
        })
        .collect()
}

// ------------------------------------------------------------------------------------ kế hoạch thật từ cây

fn flatten(n: &Node, out: &mut Vec<(TreeNode<'static>, bool)>) {
    for child in &n.children {
        flatten(child, out);
        out.push((
            TreeNode {
                kind: NodeKind::Layer,
                desc: TargetDesc::viewport(child.size, FMT),
                slot: PoolSlot(0),
                clear: CLEAR,
                children: child.children.len() as u32,
                effects: None,
            },
            child.msaa,
        ));
    }
}

/// Kế hoạch của khung có cây `root`; lần khai thứ `k` dùng ô `slot(k)`.
fn build(root: &Node, slot: impl Fn(usize) -> PoolSlot) -> FramePlan {
    let mut flat = Vec::new();
    flatten(root, &mut flat);
    let mut declared = 0;
    let mut nodes = Vec::new();
    for (mut tree_node, msaa) in flat.iter().copied() {
        tree_node.slot = slot(declared);
        declared += 1 + usize::from(msaa);
        nodes.push(tree_node);
    }
    let mut plan = FramePlan::new();
    let mut skipped = vec![false; nodes.len()];
    let outcome = plan
        .tree(&nodes, &mut skipped, true, |plan, i, size| {
            if !flat[i].1 {
                return Ok(None);
            }
            let next = slot(plan.transients().len());
            plan.declare(
                TargetDesc::msaa(size, FMT),
                TargetKind::MsaaAttachment,
                next,
            )
            .map(Some)
        })
        .expect("dựng cây");
    let attachment = root.msaa.then(|| {
        let next = slot(plan.transients().len());
        plan.declare(
            TargetDesc::msaa(SURFACE, FMT),
            TargetKind::MsaaAttachment,
            next,
        )
        .expect("attachment của lớp chính")
    });
    plan.root(
        PlanPath::Direct,
        LayerIndex(nodes.len() as u32),
        CLEAR,
        outcome.root_reads,
        SURFACE,
        attachment,
    );
    plan
}

fn check(plan: &FramePlan, pool: &Lent) -> Result<Lifetimes, PlanError> {
    let mut pins = FramePins::default();
    for slot in 0..pool.0.len() {
        pins.insert(PoolSlot(slot as u32));
    }
    plan.validate(&PlanEnv {
        surface: TargetDesc {
            size: SURFACE,
            format: FMT,
            samples: 1,
            usage: TargetUsage::ATTACHMENT,
        },
        scene_valid: false,
        pool,
        pins: &pins,
    })
}

/// Dựng kế hoạch một ô mỗi target, gán lại ô, dựng lại kế hoạch với ô đã gán và kiểm nó. Trả byte trước và sau.
fn alias_tree(root: &Node, what: &str) -> (u64, u64) {
    let plan = build(root, |k| PoolSlot(k as u32));
    let pool = Lent(plan.transients().iter().map(|decl| decl.desc).collect());
    check(&plan, &pool).unwrap_or_else(|e| panic!("{what}: kế hoạch gốc: {e:?}"));
    let requests: Vec<AliasRequest> = plan
        .transients()
        .iter()
        .zip(plan.spans())
        .map(|(decl, span)| AliasRequest {
            desc: decl.desc,
            span,
            held: decl.slot,
        })
        .collect();
    assert_eq!(
        requests.len(),
        pool.0.len(),
        "{what}: mỗi target một khoảng"
    );
    let slots = assign(&requests);
    assert_eq!(slots.len(), requests.len(), "{what}: mỗi target một ô");

    let mut used = slots.clone();
    used.sort_unstable();
    used.dedup();
    let mut spans = Vec::new();
    model_spans(root, true, &mut 0, &mut spans);
    let mut physical = 0;
    for (key, most) in model_overlap(&spans) {
        let of_key = used
            .iter()
            .filter(|slot| {
                let desc = pool.0[slot.0 as usize];
                (desc.size.0, desc.size.1, desc.samples) == key
            })
            .count();
        assert_eq!(of_key, most, "{what}: số ô của khoá {key:?}");
        physical += key_bytes(key) * most as u64;
    }
    let bytes: u64 = used
        .iter()
        .map(|slot| pool.0[slot.0 as usize].bytes())
        .sum();
    assert_eq!(bytes, physical, "{what}: byte vật lý");

    let aliased = build(root, |k| slots[k]);
    check(&aliased, &pool).unwrap_or_else(|e| panic!("{what}: kế hoạch đã gán ô: {e:?}"));
    (pool.0.iter().map(TargetDesc::bytes).sum(), bytes)
}

/// Ba cảnh cố định của A.1 (cột "exact", thứ tự "single") rồi ≥ 10.000 cây ngẫu nhiên.
#[test]
fn alias_matches_interval_model() {
    let s20 = |msaa| Node {
        size: SURFACE,
        msaa,
        children: (0..20).map(|_| node((600, 450), Vec::new())).collect(),
    };
    let s10x2 = node(
        SURFACE,
        (0..10)
            .map(|_| node((400, 300), vec![node((200, 150), Vec::new())]))
            .collect(),
    );
    assert_eq!(alias_tree(&s20(false), "S20"), (21_600_000, 21_600_000));
    assert_eq!(
        alias_tree(&s20(true), "S20 gốc 4 mẫu"),
        (54_777_600, 54_777_600)
    );
    assert_eq!(alias_tree(&s10x2, "S10x2"), (6_000_000, 4_920_000));

    let mut rng = Rng(0x2026_1220);
    let (mut cases, mut gained) = (0u32, 0u32);
    while cases < 10_000 {
        let msaa = rng.chance(20);
        let mut budget = 1 + rng.below(40);
        let children = random_children(&mut rng, 0, &mut budget);
        if children.is_empty() {
            continue;
        }
        let root = Node {
            size: SURFACE,
            msaa,
            children,
        };
        let (before, after) = alias_tree(&root, &format!("cây {cases}"));
        gained += u32::from(after < before);
        cases += 1;
    }
    println!("MODEL alias trees={cases} gained={gained}");
    assert!(gained > 1_000, "chỉ {gained} cây dùng chung được ô");
}

fn viewport(size: (u32, u32), span: (usize, usize), held: u32) -> AliasRequest {
    AliasRequest {
        desc: TargetDesc::viewport(size, FMT),
        span,
        held: PoolSlot(held),
    }
}

/// Khoảng ngẫu nhiên không ràng buộc hình cây (kế hoạch tách pass của pa3a cũng rơi vào đây): không chồng trên một ô,
/// và số ô mỗi khoá bằng độ chồng lớn nhất.
#[test]
fn alias_is_optimal_on_random_intervals() {
    let mut rng = Rng(0x1_74A1);
    for case in 0..10_000 {
        let n = 1 + rng.below(24) as usize;
        let requests: Vec<AliasRequest> = (0..n)
            .map(|k| {
                let first = rng.below(20) as usize;
                let size = [(8, 8), (16, 4), (5, 3)][rng.below(3) as usize];
                // Ô giữ đánh số ngược để thứ tự ô khác thứ tự khai.
                viewport(size, (first, first + rng.below(8) as usize), (n - k) as u32)
            })
            .collect();
        let slots = assign(&requests);
        assert_eq!(slots.len(), n);
        for i in 0..n {
            for j in 0..i {
                let ((a, b), (c, d)) = (requests[i].span, requests[j].span);
                assert!(
                    slots[i] != slots[j]
                        || (requests[i].desc == requests[j].desc && (b < c || d < a)),
                    "ca {case}: target {j} và {i} chung ô: {requests:?}"
                );
            }
        }
        let spans: Vec<(Key, usize, usize)> = requests
            .iter()
            .map(|r| ((r.desc.size.0, r.desc.size.1, 1), r.span.0, r.span.1))
            .collect();
        let most: usize = model_overlap(&spans).iter().map(|o| o.1).sum();
        let mut used = slots;
        used.sort_unstable();
        used.dedup();
        assert_eq!(used.len(), most, "ca {case}: {requests:?}");
    }
}

/// Ô chỉ rảnh **sau** pass dùng cuối: target bắt đầu ở đúng pass đó không lấy được, bắt đầu ở pass kế thì lấy.
#[test]
fn alias_never_same_pass() {
    let at = |first| assign(&[viewport((8, 8), (0, 2), 0), viewport((8, 8), (first, 5), 1)]);
    assert_eq!(at(2), [PoolSlot(0), PoolSlot(1)]);
    assert_eq!(at(3), [PoolSlot(0), PoolSlot(0)]);
}

/// Khác một trường bất kỳ của khoá thì không dùng chung, kể cả khi số byte bằng nhau.
#[test]
fn alias_keeps_full_key() {
    let base = TargetDesc::viewport((8, 8), FMT);
    let others = [
        TargetDesc {
            size: (16, 4),
            ..base
        },
        TargetDesc {
            format: TargetFormat::Output { bytes_per_pixel: 8 },
            ..base
        },
        TargetDesc { samples: 4, ..base },
        TargetDesc {
            usage: TargetUsage::ATTACHMENT,
            ..base
        },
    ];
    let pair = |desc| {
        assign(&[
            viewport((8, 8), (0, 1), 0),
            AliasRequest {
                desc,
                span: (2, 3),
                held: PoolSlot(1),
            },
        ])
    };
    for desc in others {
        assert_eq!(pair(desc), [PoolSlot(0), PoolSlot(1)], "{desc:?}");
    }
    assert_eq!(pair(base), [PoolSlot(0), PoolSlot(0)]);
}

/// Nhiều ô rảnh thì lấy chỉ số nhỏ nhất, bất kể thứ tự khai; target không pass nào dùng giữ ô của nó và không
/// nhường ô đó cho ai.
#[test]
fn alias_takes_the_lowest_free_slot() {
    let slots = assign(&[
        viewport((8, 8), (5, 6), 9),
        viewport((8, 8), (0, 1), 7),
        viewport((8, 8), (0, 1), 3),
        viewport((8, 8), (usize::MAX, 0), 1),
    ]);
    assert_eq!(slots, [PoolSlot(3), PoolSlot(7), PoolSlot(3), PoolSlot(1)]);
}

/// Vùng vẽ của pass không đổi theo ô: gán ô chỉ đổi `TransientDecl::slot`.
#[test]
fn alias_changes_only_slots() {
    let root = node(
        SURFACE,
        (0..3)
            .map(|_| node((40, 30), vec![node((20, 15), Vec::new())]))
            .collect(),
    );
    let one = build(&root, |k| PoolSlot(k as u32));
    let shared = build(&root, |k| PoolSlot([0, 1, 0, 3, 0, 5][k]));
    assert_eq!(one.passes(), shared.passes());
    assert_eq!(one.spans(), shared.spans());
    assert_eq!(one.passes()[0].region, PixelRect::full((20, 15)));
}
