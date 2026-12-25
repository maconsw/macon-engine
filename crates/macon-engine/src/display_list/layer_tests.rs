//! Test của WP-LAYER b2 (`changes/WP-LAYER.md` 3.3, hàng b2 của mục 5): mô hình dữ liệu của lớp trong display list.
//! ADR 0019 X1 phần opacity; X2 trừ các ca lỗi của `with_effects` (hoãn sang WP-BLUR, Q-L3): độ sâu lớp xuyên `Clip`,
//! `Segment`, `Viewport` (gồm `ViewportPrimitive::content` gán thẳng), độ sâu clip xuyên `Layer`, trần lồng chung có định
//! danh hai đầu, ca stack 10 000 tầng trên luồng 1 MiB, ca vượt trần lớp, mô hình tham chiếu không kẹp mở rộng thêm nút
//! lớp, và các đột biến `DEPTH_MUTATION` của X2; cộng `layer_count` (3.3). Phần "vẽ" của X2 (ca stack vẽ, `nested_too_deep`
//! khi vẽ) chờ bộ vẽ có lớp (b4, b6): ở b2 bộ vẽ bỏ qua cả lớp.

use std::sync::Arc;

use super::deep;
use super::layer::{CacheHint, LayerPrimitive, LayerShape, MAX_LAYER_DEPTH};
use super::*;
use crate::geometry::{Point, Size};
use crate::graphics::effect::BackdropFilter;

fn area(w: f32, h: f32) -> Rect {
    Rect::new(Point::new(0.0, 0.0), Size::new(w, h))
}

fn text_leaf() -> DisplayList {
    let mut leaf = DisplayList::new();
    leaf.push_text(TextPrimitive::new(
        Point::new(0.0, 0.0),
        "a",
        Color::BLACK,
        TextStyle::new(12.0),
    ));
    leaf
}

/// List chỉ có lớp `layer`.
fn with_layer(layer: LayerPrimitive) -> DisplayList {
    let mut list = DisplayList::new();
    list.push(Primitive::Layer(layer));
    list
}

/// List chỉ có lớp bao `content`; lỗi của `LayerPrimitive::new` thành chuỗi.
fn layered(content: impl Into<Arc<DisplayList>>, what: &str) -> Result<DisplayList, String> {
    LayerPrimitive::new(content)
        .map(with_layer)
        .map_err(|e| format!("{what}: {e}"))
}

fn with_segment(key: u64, content: impl Into<Arc<DisplayList>>) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_segment(SegmentPrimitive::new(SegmentKey(key), content));
    list
}

fn clip_shape() -> ClipShape {
    ClipShape::Rect(area(10.0, 10.0))
}

fn with_clip(content: DisplayList, what: &str) -> Result<DisplayList, String> {
    let group = ClipGroup::new(clip_shape(), content).map_err(|e| format!("{what}: {e}"))?;
    let mut list = DisplayList::new();
    list.push_clip(group);
    Ok(list)
}

/// List chỉ có viewport bao `content`; `assigned`: `content` gán thẳng vào trường công khai sau `new`, trước `push`.
fn with_viewport(content: DisplayList, assigned: bool) -> DisplayList {
    let viewport = if assigned {
        let mut viewport =
            ViewportPrimitive::new(area(10.0, 10.0), Color::BLACK, DisplayList::new());
        viewport.content = Box::new(content);
        viewport
    } else {
        ViewportPrimitive::new(area(10.0, 10.0), Color::BLACK, content)
    };
    let mut list = DisplayList::new();
    list.push_viewport(viewport);
    list
}

fn ensure(ok: bool, what: impl FnOnce() -> String) -> Result<(), String> {
    if ok { Ok(()) } else { Err(what()) }
}

/// Lớp thứ `MAX_LAYER_DEPTH + 1` bao `content` (dùng chung qua `Arc`): `InvalidEffect`, không panic, và `content`
/// không đổi so với bản chụp trước lời gọi (`==`, `depth()`, `layer_depth()`).
fn rejects_one_more_layer(content: DisplayList, what: &str) -> Result<(), String> {
    let snapshot = content.clone();
    let shared = Arc::new(content);
    match LayerPrimitive::new(Arc::clone(&shared)) {
        Err(Error::InvalidEffect(_)) => {}
        Err(e) => return Err(format!("{what}: lớp vượt trần trả lỗi khác: {e}")),
        Ok(_) => return Err(format!("{what}: lớp vượt trần được nhận")),
    }
    ensure(
        *shared == snapshot
            && shared.depth() == snapshot.depth()
            && shared.layer_depth() == snapshot.layer_depth()
            && shared.layer_depth() == MAX_LAYER_DEPTH,
        || format!("{what}: list đổi sau lời gọi bị từ chối"),
    )
}

// ------------------------------------------------------------------ X2: các ca có tên (trả lỗi để test đột biến dùng lại)

/// X2: lồng `MAX_LAYER_DEPTH + 1` lớp xuyên `Clip` (`Layer → Clip → Layer …`) ⇒ `InvalidEffect`.
fn case_layer_depth_through_clip() -> Result<(), String> {
    let mut list = text_leaf();
    for n in 1..=MAX_LAYER_DEPTH {
        list = with_clip(layered(list, &format!("lớp {n}"))?, &format!("clip {n}"))?;
        ensure(list.layer_depth() == n, || {
            format!("xuyên clip: layer_depth {} sau {n} lớp", list.layer_depth())
        })?;
    }
    rejects_one_more_layer(list, "xuyên clip")
}

/// X2: độ sâu clip vượt `MAX_CLIP_DEPTH` xuyên `Layer`, theo mẫu `Clip → Layer → Segment → Clip …` (lớp ở
/// `MAX_LAYER_DEPTH` tầng trong cùng để mọi `LayerPrimitive::new` trả `Ok`) ⇒ `InvalidClip`.
fn case_clip_depth_through_layers() -> Result<(), String> {
    let mut list = DisplayList::new();
    for n in 1..=MAX_CLIP_DEPTH {
        list = with_clip(list, &format!("clip {n}"))?;
        if n <= MAX_LAYER_DEPTH {
            list = layered(with_segment(n as u64, list), &format!("lớp {n}"))?;
        }
    }
    ensure(list.max_clip_depth() == MAX_CLIP_DEPTH, || {
        format!("độ sâu clip {} xuyên lớp", list.max_clip_depth())
    })?;
    match ClipGroup::new(clip_shape(), list) {
        Err(Error::InvalidClip(_)) => Ok(()),
        Err(e) => Err(format!("clip thứ MAX + 1 xuyên lớp trả lỗi khác: {e}")),
        Ok(_) => Err("clip thứ MAX_CLIP_DEPTH + 1 xuyên lớp được nhận".into()),
    }
}

/// X2: `Layer → Segment → Layer …`: segment lồng nhiều tầng giữa hai lớp không tăng độ sâu lớp; đúng
/// `MAX_LAYER_DEPTH` lớp ⇒ `Ok`, thêm một ⇒ `InvalidEffect`.
fn case_layer_depth_through_segments() -> Result<(), String> {
    let mut list = text_leaf();
    for n in 1..=MAX_LAYER_DEPTH {
        list = layered(list, &format!("lớp {n}"))?;
        for k in 0..3 {
            list = with_segment((10 * n + k) as u64, list);
            ensure(list.layer_depth() == n, || {
                format!(
                    "xuyên segment: layer_depth {} sau {n} lớp",
                    list.layer_depth()
                )
            })?;
        }
    }
    rejects_one_more_layer(list, "xuyên segment")
}

/// X2: `Layer → Viewport → Layer …` cũng đếm (viewport không đặt lại độ sâu lớp, Q24), xen kẽ viewport dựng bằng
/// `new` và viewport có `content` gán thẳng trước `push_viewport`.
fn case_layer_depth_through_viewport() -> Result<(), String> {
    let mut list = text_leaf();
    for n in 1..=MAX_LAYER_DEPTH {
        list = with_viewport(layered(list, &format!("lớp {n}"))?, n.is_multiple_of(2));
        ensure(list.layer_depth() == n, || {
            format!(
                "xuyên viewport: layer_depth {} sau {n} lớp",
                list.layer_depth()
            )
        })?;
    }
    rejects_one_more_layer(with_viewport(list, true), "xuyên viewport gán thẳng")
}

/// Nhãn định danh của một lệnh lồng trong chuỗi: loại và khoá (segment: `SegmentKey`; lớp: khoá của
/// `CacheHint::Retain`); nhóm clip và viewport không có khoá.
fn label(primitive: &Primitive) -> Option<String> {
    Some(match primitive {
        Primitive::Segment(s) => format!("S{}", s.key().0),
        Primitive::Layer(l) => match l.cache_hint() {
            CacheHint::Retain(key) => format!("L{}", key.0),
            CacheHint::None => "L?".into(),
        },
        Primitive::Clip(_) => "C".into(),
        Primitive::Viewport(_) => "V".into(),
        _ => return None,
    })
}

/// Duyệt chuỗi (mỗi list có tối đa một lệnh lồng) từ ngoài vào: nhãn các lệnh lồng, và `too_deep` của từng list
/// (gốc là phần tử 0).
fn walk_chain(root: &DisplayList) -> Result<(Vec<String>, Vec<usize>), String> {
    let (mut labels, mut too_deep) = (Vec::new(), Vec::new());
    let mut list = root;
    loop {
        too_deep.push(list.too_deep());
        let mut nested = list.iter().filter(|p| p.nested().is_some());
        let Some(primitive) = nested.next() else {
            return Ok((labels, too_deep));
        };
        ensure(nested.next().is_none(), || {
            "chuỗi có hai lệnh lồng cùng tầng".into()
        })?;
        labels.push(label(primitive).expect("lệnh lồng có nhãn"));
        list = primitive.nested().expect("lệnh lồng");
    }
}

/// Loại lệnh ở độ sâu `d` (2 ..= `MAX_SEGMENT_DEPTH + 1`) của chuỗi trần lồng chung: segment, lớp, clip, viewport xen
/// kẽ; lớp chỉ ở chỗ còn trong trần lớp (`layers_left`), còn lại là segment.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Link {
    Segment,
    Layer,
    Clip,
    Viewport,
}

/// X2 trần lồng chung (E-D1, kẹp lúc dựng): chuỗi `Segment`/`Layer`/`Clip`/`Viewport` xen kẽ đúng `MAX_SEGMENT_DEPTH`
/// tầng (tối đa `MAX_LAYER_DEPTH` lớp và độ sâu clip trong trần trên mọi đường, nên mọi hàm dựng trả `Ok`) ⇒ giữ
/// nguyên; thêm một `Segment` ngoài cùng ⇒ `depth() == MAX_SEGMENT_DEPTH`, lệnh vừa thêm được giữ, lệnh ở độ sâu
/// `MAX_SEGMENT_DEPTH + 1` (đầu trong của chuỗi cũ) bị bỏ cùng nội dung (lá chữ ⇒ `has_text() == false`), `too_deep`
/// bằng 1 ở đúng list trực tiếp chứa nó và 0 ở mọi list khác. Có định danh: segment ở độ sâu `d` mang khoá `d`, lớp
/// mang `CacheHint::Retain(1000 + d)`; dãy nhãn từ ngoài vào so với mô hình. `innermost_layer`: biến thể lệnh ở độ sâu
/// `MAX_SEGMENT_DEPTH + 1` là lớp ⇒ lớp đó bị bỏ và `layer_depth()` tính lại.
fn case_shared_cap_keeps_pushed_command(innermost_layer: bool) -> Result<(), String> {
    let deepest = MAX_SEGMENT_DEPTH + 1;
    // Kế hoạch từ trong ra: lớp ở độ sâu chia hết cho 4 (và ở `deepest` nếu chọn) tới khi hết trần lớp.
    let mut links = Vec::new();
    let mut layers_left = MAX_LAYER_DEPTH;
    for d in (2..=deepest).rev() {
        let want = if d == deepest {
            if innermost_layer {
                Link::Layer
            } else {
                Link::Segment
            }
        } else {
            [Link::Layer, Link::Clip, Link::Viewport, Link::Segment][d % 4]
        };
        let link = if want == Link::Layer && layers_left == 0 {
            Link::Segment
        } else {
            want
        };
        layers_left -= usize::from(link == Link::Layer);
        links.push((d, link));
    }
    let label_of = |d: usize, link: Link| match link {
        Link::Segment => format!("S{d}"),
        Link::Layer => format!("L{}", 1000 + d),
        Link::Clip => "C".into(),
        Link::Viewport => "V".into(),
    };
    let mut chain = text_leaf();
    for &(d, link) in &links {
        chain = match link {
            Link::Segment => with_segment(d as u64, chain),
            Link::Layer => with_layer(
                LayerPrimitive::new(chain)
                    .map_err(|e| format!("lớp ở độ sâu {d}: {e}"))?
                    .with_cache_hint(CacheHint::Retain(SegmentKey(1000 + d as u64))),
            ),
            Link::Clip => with_clip(chain, &format!("clip ở độ sâu {d}"))?,
            Link::Viewport => with_viewport(chain, d % 8 == 2),
        };
    }
    let layers_in = |range: std::ops::RangeInclusive<usize>| {
        links
            .iter()
            .filter(|(d, link)| range.contains(d) && *link == Link::Layer)
            .count()
    };
    // Trước khi thêm: đúng trần, giữ nguyên.
    let (labels, too_deep) = walk_chain(&chain)?;
    let want: Vec<String> = (2..=deepest)
        .map(|d| label_of(d, links[deepest - d].1))
        .collect();
    ensure(chain.depth() == MAX_SEGMENT_DEPTH, || {
        format!("chuỗi đúng trần: depth {}", chain.depth())
    })?;
    ensure(labels == want, || {
        format!("chuỗi đúng trần: nhãn {labels:?}")
    })?;
    ensure(too_deep.iter().all(|&n| n == 0), || {
        format!("chuỗi đúng trần: too_deep {too_deep:?}")
    })?;
    ensure(chain.has_text(), || "chuỗi đúng trần: mất chữ".into())?;
    ensure(chain.layer_depth() == layers_in(2..=deepest), || {
        format!("chuỗi đúng trần: layer_depth {}", chain.layer_depth())
    })?;
    deep::measured_depth(&chain).map_err(|e| format!("chuỗi đúng trần: {e}"))?;
    // Thêm một segment ngoài cùng (khoá 1, độ sâu 1).
    let chain = with_segment(1, chain);
    let (labels, too_deep) = walk_chain(&chain)?;
    let mut want: Vec<String> = vec!["S1".into()];
    want.extend((2..deepest).map(|d| label_of(d, links[deepest - d].1)));
    ensure(chain.depth() == MAX_SEGMENT_DEPTH, || {
        format!("sau khi thêm: depth {}", chain.depth())
    })?;
    ensure(labels == want, || {
        format!("sau khi thêm: nhãn {labels:?}, mô hình {want:?}")
    })?;
    let mut want_too_deep = vec![0; MAX_SEGMENT_DEPTH + 1];
    want_too_deep[MAX_SEGMENT_DEPTH] = 1;
    ensure(too_deep == want_too_deep, || {
        format!("sau khi thêm: too_deep {too_deep:?}")
    })?;
    ensure(!chain.has_text(), || "sau khi thêm: chữ ở lá còn".into())?;
    ensure(chain.layer_depth() == layers_in(2..=deepest - 1), || {
        format!("sau khi thêm: layer_depth {}", chain.layer_depth())
    })?;
    ensure(
        chain.layer_count() as usize == layers_in(2..=deepest - 1),
        || format!("sau khi thêm: layer_count {}", chain.layer_count()),
    )?;
    deep::measured_depth(&chain).map_err(|e| format!("sau khi thêm: {e}"))?;
    Ok(())
}

/// Chuỗi của ca stack: `levels` tầng lồng, đúng `MAX_LAYER_DEPTH` tầng là lớp (ở độ sâu 7, 14, …, 56: trong
/// `MAX_SEGMENT_DEPTH` tầng ngoài cùng, còn lại sau kẹp, kể cả khi bọc thêm một tầng cho ca vượt trần lớp), mọi tầng
/// còn lại là segment; lá chữ ở trong cùng.
#[cfg(not(target_arch = "wasm32"))]
fn stack_chain(levels: usize) -> Result<DisplayList, String> {
    let mut chain = text_leaf();
    for i in 1..=levels {
        let depth = levels - i + 1;
        chain = if depth.is_multiple_of(7) && depth / 7 <= MAX_LAYER_DEPTH {
            layered(chain, &format!("lớp ở độ sâu {depth}"))?
        } else {
            with_segment(depth as u64, chain)
        };
    }
    Ok(chain)
}

/// X2 ca stack: 10 000 tầng, đúng `MAX_LAYER_DEPTH` lớp ⇒ mọi `LayerPrimitive::new` trả `Ok`, kẹp còn
/// `MAX_SEGMENT_DEPTH`, `layer_depth() == MAX_LAYER_DEPTH`; `Clone`, `Debug`, `==`, huỷ, `has_text`, `iter_flat`.
/// Ca vượt trần lớp, riêng: thêm lớp thứ `MAX_LAYER_DEPTH + 1` trên cùng đường, xuyên `Segment` và xuyên `Viewport`
/// ⇒ `InvalidEffect`, list không đổi. Chạy trên luồng nào gọi nó (test dưới: luồng 1 MiB).
#[cfg(not(target_arch = "wasm32"))]
fn case_ten_thousand_levels() -> Result<(), String> {
    let chain = stack_chain(10_000)?;
    ensure(chain.depth() == MAX_SEGMENT_DEPTH, || {
        format!("depth {}", chain.depth())
    })?;
    ensure(chain.layer_depth() == MAX_LAYER_DEPTH, || {
        format!("layer_depth {}", chain.layer_depth())
    })?;
    ensure(chain.layer_count() as usize == MAX_LAYER_DEPTH, || {
        format!("layer_count {}", chain.layer_count())
    })?;
    ensure(!chain.has_text(), || "chữ ở lá sâu hơn trần còn".into())?;
    deep::measured_depth(&chain)?;
    let copy = chain.clone();
    ensure(copy == chain, || "bản chép khác".into())?;
    ensure(!format!("{chain:?}").is_empty(), || "Debug rỗng".into())?;
    // `iter_flat` đi xuyên segment, trả lớp ngoài cùng (độ sâu 7) nguyên khối.
    let flat: Vec<&Primitive> = chain.iter_flat().collect();
    ensure(
        flat.len() == 1 && matches!(flat[0], Primitive::Layer(_)),
        || format!("iter_flat trả {} lệnh", flat.len()),
    )?;
    drop(copy);
    rejects_one_more_layer(with_segment(0, chain.clone()), "xuyên segment")?;
    rejects_one_more_layer(with_viewport(chain, false), "xuyên viewport")?;
    Ok(())
}

// ------------------------------------------------------------------ test

#[test]
fn x2_layer_depth_through_clip() {
    case_layer_depth_through_clip().unwrap();
}

#[test]
fn x2_clip_depth_through_layers() {
    case_clip_depth_through_layers().unwrap();
}

#[test]
fn x2_layer_depth_through_segments() {
    case_layer_depth_through_segments().unwrap();
}

#[test]
fn x2_layer_depth_through_viewport() {
    case_layer_depth_through_viewport().unwrap();
}

#[test]
fn x2_shared_cap_keeps_pushed_command() {
    case_shared_cap_keeps_pushed_command(false).unwrap();
    case_shared_cap_keeps_pushed_command(true).unwrap();
}

/// X2 ca stack trên luồng có stack 1 MiB (cỡ luồng chính Windows, như `offscreen_segment_depth_fits_a_one_mib_stack`
/// của E-D1). Không tràn stack là đạt. Phần vẽ của ca này chờ bộ vẽ có lớp (b4, b6).
// Dùng luồng; wasm32 không có luồng (ADR 0018).
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn x2_ten_thousand_levels_fit_a_one_mib_stack() {
    std::thread::Builder::new()
        .name("x2_ten_thousand_levels_fit_a_one_mib_stack/1MiB".into())
        .stack_size(1 << 20)
        .spawn(case_ten_thousand_levels)
        .expect("luồng 1 MiB")
        .join()
        .expect("ca stack chạy hết trên stack 1 MiB")
        .unwrap();
}

/// X2, mô hình tham chiếu không kẹp của E-D1 mở rộng thêm nút lớp: list ngẫu nhiên lồng sâu bất kỳ có lớp (mọi đường
/// dựng của `deep`) giữ bất biến độ sâu, độ sâu lớp, số lớp, độ sâu clip; nội dung giữ lại, số lệnh bị kẹp, `has_text`
/// khớp mô hình; chép, so, in, `loose_skeleton`, `iter_flat` chạy trên luồng test.
#[test]
fn x2_random_lists_with_layers_keep_the_invariants() {
    let mut layers = 0_u64;
    for seed in 0..48_u64 {
        let levels = [0, 1, 7, 40, 63, 64, 65, 100, 300, 3_000][seed as usize % 10];
        let built = deep::random_with_layers(5_300 + seed, levels);
        if let Err(e) = built.check() {
            panic!("hạt {seed}, {levels} tầng: {e}");
        }
        let list = &built.list;
        layers += u64::from(list.layer_count());
        let copy = list.clone();
        assert!(copy == *list, "hạt {seed}");
        drop(copy);
        assert!(!format!("{list:?}").is_empty());
        deep::measured_depth(&list.loose_skeleton()).expect("bộ khung giữ bất biến");
        assert!(
            list.iter_flat()
                .all(|p| !matches!(p, Primitive::Segment(_)))
        );
    }
    assert!(layers > 0, "bộ sinh phải tạo lớp");
}

/// Đặt một đột biến độ sâu cho luồng này; khi bị huỷ (kể cả khi test panic) đặt lại `None`.
struct MutationGuard;

impl MutationGuard {
    fn set(m: DepthMutation) -> Self {
        DEPTH_MUTATION.with(|c| c.set(m));
        Self
    }
}

impl Drop for MutationGuard {
    fn drop(&mut self) {
        DEPTH_MUTATION.with(|c| c.set(DepthMutation::None));
    }
}

/// X2, đột biến (hook `DEPTH_MUTATION` của E-D1 thêm biến thể): mỗi đột biến làm ca có tên tương ứng đỏ, trong khi
/// mọi ca xanh khi không đột biến; và phép kiểm của mô hình tham chiếu bắt nó ở ít nhất một hạt của list ngẫu nhiên có
/// lớp. Ca được chạy với số tầng vừa phải (không có ca stack), nên list đột biến vẫn huỷ an toàn.
#[test]
fn x2_depth_mutations_are_caught() {
    type Case = fn() -> Result<(), String>;
    let shared_cap: Case = || case_shared_cap_keeps_pushed_command(false);
    let cases: [(DepthMutation, &str, Case); 6] = [
        (
            DepthMutation::LayerNotCounted,
            "trần lồng chung",
            shared_cap,
        ),
        (
            DepthMutation::LayerContentNotLimited,
            "trần lồng chung",
            shared_cap,
        ),
        (
            DepthMutation::LayerDepthSkipsSegment,
            "độ sâu lớp xuyên segment",
            case_layer_depth_through_segments,
        ),
        (
            DepthMutation::LayerDepthResetsAtViewport,
            "độ sâu lớp xuyên viewport",
            case_layer_depth_through_viewport,
        ),
        (
            DepthMutation::ClipDepthSkipsLayer,
            "độ sâu clip xuyên lớp",
            case_clip_depth_through_layers,
        ),
        (
            DepthMutation::PushDropsItself,
            "trần lồng chung",
            shared_cap,
        ),
    ];
    let levels = |seed: u64| [70, 100, 150][seed as usize % 3];
    for (_, name, case) in &cases {
        case().unwrap_or_else(|e| panic!("{name} đỏ khi không đột biến: {e}"));
    }
    for seed in 0..64_u64 {
        if let Err(e) = deep::random_with_layers(8_200 + seed, levels(seed)).check() {
            panic!("hạt {seed} đỏ khi không đột biến: {e}");
        }
    }
    for (mutation, name, case) in cases {
        let _mutation = MutationGuard::set(mutation);
        match case() {
            Err(e) => eprintln!("MUTATION {mutation:?}: ca {name}: {e}"),
            Ok(()) => panic!("{mutation:?}: ca {name} vẫn xanh"),
        }
        let caught = (0..64_u64).find_map(|seed| {
            deep::random_with_layers(8_200 + seed, levels(seed))
                .check()
                .err()
                .map(|e| (seed, e))
        });
        let Some((seed, error)) = caught else {
            panic!("{mutation:?}: không hạt ngẫu nhiên nào bắt được");
        };
        eprintln!("MUTATION {mutation:?}: hạt {seed}: {error}");
    }
}

// ------------------------------------------------------------------ X1 phần opacity, hình, so sánh

/// X1 phần opacity: `with_opacity` kẹp vào `[0, 1]`; NaN, âm, vô cực âm ⇒ 0; vô cực dương, quá 1 ⇒ 1; mặc định 1.
#[test]
fn x1_layer_opacity_is_clamped() {
    let base = || LayerPrimitive::new(DisplayList::new()).expect("lớp rỗng");
    assert_eq!(base().opacity(), 1.0);
    for (raw, want) in [
        (f32::NAN, 0.0),
        (-0.5, 0.0),
        (f32::NEG_INFINITY, 0.0),
        (f32::INFINITY, 1.0),
        (1.5, 1.0),
        (f32::MAX, 1.0),
        (0.0, 0.0),
        (0.25, 0.25),
        (1.0, 1.0),
    ] {
        let layer = base().with_opacity(raw);
        assert_eq!(layer.opacity(), want, "{raw}");
        assert!((0.0..=1.0).contains(&layer.opacity()), "{raw}");
    }
    // Đặt lại thay giá trị cũ.
    assert_eq!(base().with_opacity(0.3).with_opacity(0.7).opacity(), 0.7);
}

/// `LayerShape::rounded_rect` (3.3): rect không hữu hạn hoặc rộng/cao `<= 0` ⇒ `InvalidEffect`; bán kính NaN ⇒ 0, kẹp
/// `[0, min(w, h) / 2]`. Hình, opacity, gợi ý cache lưu và đọc lại được; mặc định không hình, không gợi ý.
#[test]
fn layer_shape_and_parameters_are_validated_and_stored() {
    let bad = [
        area(0.0, 10.0),
        area(10.0, 0.0),
        area(-5.0, 10.0),
        area(10.0, f32::NAN),
        area(f32::INFINITY, 10.0),
        Rect::new(Point::new(f32::NAN, 0.0), Size::new(5.0, 5.0)),
        Rect::new(Point::new(0.0, f32::NEG_INFINITY), Size::new(5.0, 5.0)),
    ];
    for rect in bad {
        assert!(
            matches!(
                LayerShape::rounded_rect(rect, 1.0),
                Err(Error::InvalidEffect(_))
            ),
            "{rect:?}"
        );
    }
    for (raw, want) in [
        (f32::NAN, 0.0),
        (-3.0, 0.0),
        (f32::NEG_INFINITY, 0.0),
        (4.0, 4.0),
        (100.0, 10.0),
        (f32::INFINITY, 10.0),
    ] {
        let LayerShape::RoundedRect { radius, .. } =
            LayerShape::rounded_rect(area(40.0, 20.0), raw).expect("hình hợp lệ");
        assert_eq!(radius, want, "{raw}");
    }
    let base = LayerPrimitive::new(DisplayList::new()).expect("lớp rỗng");
    assert_eq!((base.shape(), base.cache_hint()), (None, CacheHint::None));
    let shape = LayerShape::rounded_rect(area(40.0, 20.0), 4.0).expect("hình");
    let layer = base
        .with_shape(shape.clone())
        .with_cache_hint(CacheHint::Retain(SegmentKey(9)));
    assert_eq!(layer.shape(), Some(&shape));
    assert_eq!(layer.cache_hint(), CacheHint::Retain(SegmentKey(9)));
    assert_eq!(CacheHint::default(), CacheHint::None);
}

/// `LayerShape` không `Copy` (#243): hình path sẽ giữ `Arc`, bỏ `Copy` sau khi kiểu đã công khai là phá API.
#[test]
fn layer_shape_is_not_copy() {
    // Hằng gắn trực tiếp (chỉ có khi `T: Copy`) thắng hằng của trait, nên đọc ra được `T` có `Copy` hay không.
    struct Probe<T>(std::marker::PhantomData<T>);
    trait NotCopy {
        const IS_COPY: bool = false;
    }
    impl<T> NotCopy for Probe<T> {}
    impl<T: Copy> Probe<T> {
        const IS_COPY: bool = true;
    }
    let (control, shape) = (Probe::<Rect>::IS_COPY, Probe::<LayerShape>::IS_COPY);
    assert!(control, "phép dò phải nhận ra kiểu Copy");
    assert!(!shape, "LayerShape không được Copy");
}

/// `==` của lớp (như segment): tham số bằng nhau và cùng con trỏ `Arc` (kể cả nội dung có NaN) hoặc nội dung bằng
/// nhau; `Clone` chỉ chép `Arc`. Cùng quy tắc ở `==` của display list (không đệ quy) và ở `Drop`.
#[test]
fn layer_equality_is_parameters_and_pointer_or_content() {
    let mut nan = DisplayList::new();
    nan.push_rect(RectPrimitive::new(
        Rect::new(Point::new(f32::NAN, 0.0), Size::new(1.0, 1.0)),
        Color::BLACK,
    ));
    let shared = Arc::new(nan.clone());
    let layer = |content: Arc<DisplayList>| LayerPrimitive::new(content).expect("lớp");
    let a = layer(Arc::clone(&shared));
    assert_eq!(a, layer(Arc::clone(&shared)), "cùng con trỏ, kể cả NaN");
    assert_ne!(a, layer(Arc::new(nan)), "NaN khác con trỏ thì khác");
    let copy = a.clone();
    assert!(
        Arc::ptr_eq(copy.content(), a.content()),
        "clone chỉ chép Arc"
    );
    let mut one = DisplayList::new();
    one.push_rect(RectPrimitive::new(area(1.0, 1.0), Color::WHITE));
    let b = layer(Arc::new(one.clone()));
    assert_eq!(
        b,
        layer(Arc::new(one.clone())),
        "khác con trỏ, nội dung bằng"
    );
    let shape = LayerShape::rounded_rect(area(4.0, 4.0), 1.0).expect("hình");
    for changed in [
        b.clone().with_opacity(0.5),
        b.clone().with_shape(shape.clone()),
        b.clone().with_cache_hint(CacheHint::Retain(SegmentKey(1))),
        layer(Arc::new(DisplayList::new())),
    ] {
        assert_ne!(b, changed, "{changed:?}");
        assert_ne!(with_layer(b.clone()), with_layer(changed), "list");
    }
    assert_eq!(with_layer(b.clone()), with_layer(b), "list cùng lớp");
    assert_ne!(
        with_layer(a),
        with_segment(0, DisplayList::new()),
        "lớp khác segment"
    );
}

// ------------------------------------------------------------------ `layer_count` (3.3)

/// `layer_count` cập nhật trong `push` (lớp, lớp lồng, lớp trong clip, segment, viewport; viewport có nội dung gán
/// thẳng trước `push_viewport` tính ở `push`), tính lại khi `limit_content` kẹp bỏ lớp (cả khi kẹp đi xuyên một lớp,
/// độ sâu lớp lưu sẵn của lớp đó cũng tính lại), và về 0 khi `clear`.
#[test]
fn layer_count_tracks_push_and_limit() {
    let empty_layer = || LayerPrimitive::new(DisplayList::new()).expect("lớp");
    let mut list = DisplayList::new();
    assert_eq!((list.layer_count(), list.layer_depth()), (0, 0));
    list.push(Primitive::Layer(empty_layer()));
    assert_eq!(list.layer_count(), 1);
    list.push(Primitive::Layer(
        LayerPrimitive::new(with_layer(empty_layer())).expect("lớp lồng"),
    ));
    assert_eq!((list.layer_count(), list.layer_depth()), (3, 2));
    list.push_clip(ClipGroup::new(clip_shape(), with_layer(empty_layer())).expect("clip"));
    list.push_segment(SegmentPrimitive::new(
        SegmentKey(1),
        with_layer(empty_layer()),
    ));
    assert_eq!(list.layer_count(), 5);
    let mut two = with_layer(empty_layer());
    two.push(Primitive::Layer(empty_layer()));
    list.push_viewport(with_viewport_primitive(two));
    assert_eq!((list.layer_count(), list.layer_depth()), (7, 2));
    deep::measured_depth(&list).expect("bất biến");
    list.clear();
    assert_eq!((list.layer_count(), list.layer_depth()), (0, 0));

    // Lớp A ở đáy chuỗi segment: đúng trần thì còn, thêm một tầng thì bị kẹp.
    let mut chain = with_layer(empty_layer());
    for key in 0..MAX_SEGMENT_DEPTH as u64 - 1 {
        chain = with_segment(key, chain);
    }
    assert_eq!(
        (chain.depth(), chain.layer_count(), chain.layer_depth()),
        (MAX_SEGMENT_DEPTH, 1, 1)
    );
    let chain = with_segment(99, chain);
    assert_eq!(
        (chain.depth(), chain.layer_count(), chain.layer_depth()),
        (MAX_SEGMENT_DEPTH, 0, 0)
    );
    deep::measured_depth(&chain).expect("bất biến");

    // Kẹp đi xuyên lớp B (ngoài cùng) bỏ lớp A (đáy): B còn, độ sâu lớp của B về 1.
    let mut chain = with_layer(empty_layer());
    for key in 0..MAX_SEGMENT_DEPTH as u64 - 2 {
        chain = with_segment(key, chain);
    }
    let chain = layered(chain, "lớp B").expect("lớp B");
    assert_eq!(
        (chain.depth(), chain.layer_count(), chain.layer_depth()),
        (MAX_SEGMENT_DEPTH, 2, 2)
    );
    let chain = with_segment(99, chain);
    assert_eq!(
        (chain.depth(), chain.layer_count(), chain.layer_depth()),
        (MAX_SEGMENT_DEPTH, 1, 1)
    );
    deep::measured_depth(&chain).expect("bất biến sau kẹp xuyên lớp");
}

fn with_viewport_primitive(content: DisplayList) -> ViewportPrimitive {
    let mut viewport = ViewportPrimitive::new(area(10.0, 10.0), Color::BLACK, DisplayList::new());
    viewport.content = Box::new(content);
    viewport
}

/// WP-BACKDROP 3.1: `backdrop_count` đếm lớp có `Backdrop` (không đếm lớp khác) xuyên lớp, clip, segment, viewport; tính
/// lại khi kẹp bỏ lớp và về 0 khi `clear`.
#[test]
fn backdrop_count_tracks_push_and_limit() {
    let plain = |content: DisplayList| LayerPrimitive::new(content).expect("lớp");
    let glass = |content: DisplayList| {
        plain(content)
            .with_shape(LayerShape::rounded_rect(area(8.0, 8.0), 2.0).expect("hình"))
            .with_effect_entries([BackdropFilter::new(8.0).into()])
            .expect("backdrop")
    };
    let one = || with_layer(glass(DisplayList::new()));
    let mut list = with_layer(plain(DisplayList::new()));
    assert_eq!(list.backdrop_count(), 0);
    list.push(Primitive::Layer(glass(DisplayList::new())));
    list.push(Primitive::Layer(glass(one())));
    list.push(Primitive::Layer(plain(one())));
    assert_eq!((list.backdrop_count(), list.layer_count()), (4, 6));
    list.push_clip(ClipGroup::new(clip_shape(), one()).expect("clip"));
    list.push_segment(SegmentPrimitive::new(SegmentKey(1), one()));
    list.push_viewport(with_viewport_primitive(one()));
    assert_eq!(list.backdrop_count(), 7);
    deep::measured_depth(&list).expect("bất biến");
    list.clear();
    assert_eq!(list.backdrop_count(), 0);

    // Backdrop ở đáy chuỗi segment, đúng trần; bọc thêm một tầng thì bị kẹp mất.
    let mut chain = one();
    for key in 0..MAX_SEGMENT_DEPTH as u64 - 1 {
        chain = with_segment(key, chain);
    }
    assert_eq!(chain.backdrop_count(), 1);
    let chain = with_segment(99, chain);
    assert_eq!(chain.backdrop_count(), 0);
    deep::measured_depth(&chain).expect("bất biến sau kẹp");
}

/// Cây `levels` tầng, mỗi tầng 16 lớp dùng chung một `Arc` nội dung (tầng dưới); `layer_count` của tầng `k` là
/// `Σ 16^j` (`j` = 1..k), dựng rẻ vì `Arc` dùng chung.
fn shared_fan(levels: usize) -> DisplayList {
    let mut list = DisplayList::new();
    for _ in 0..levels {
        let shared = Arc::new(list);
        let mut next = DisplayList::new();
        for _ in 0..16 {
            next.push(Primitive::Layer(
                LayerPrimitive::new(Arc::clone(&shared)).expect("trong trần lớp"),
            ));
        }
        list = next;
    }
    list
}

/// `layer_count` bão hoà (3.3, layerplan-fix5): 7 tầng cho 286 331 152 (đúng), 8 tầng cho `Σ 16^k` = 4 581 298 448 >
/// `u32::MAX` nên bằng `u32::MAX`. Kể cả sau `limit_content`: list chứa cây (độ sâu trong trần, không bị chạm) và một
/// chuỗi segment anh em có lớp ở đáy; bọc thêm một tầng thì kẹp bỏ lớp đáy, số lớp tính lại bằng đúng số của cây
/// (đúng hoặc bão hoà). Không gọi phép duyệt cây đầy đủ (`has_text`, `Debug`): cây có `16^8` đường.
#[test]
fn layer_count_saturates_shared_arc() {
    for (levels, want) in [(7, 286_331_152_u32), (8, u32::MAX)] {
        let tree = shared_fan(levels);
        assert_eq!(tree.layer_count(), want, "{levels} tầng");
        assert_eq!(tree.layer_depth(), levels, "{levels} tầng");
        // Anh em: lớp ở đáy chuỗi segment, đúng trần.
        let mut inner = with_layer(LayerPrimitive::new(DisplayList::new()).expect("lớp đáy"));
        for key in 0..MAX_SEGMENT_DEPTH as u64 - 1 {
            inner = with_segment(key, inner);
        }
        inner.push_segment(SegmentPrimitive::new(SegmentKey(500), tree));
        assert_eq!(inner.depth(), MAX_SEGMENT_DEPTH);
        assert_eq!(inner.layer_count(), want.saturating_add(1), "{levels} tầng");
        let outer = with_segment(600, inner);
        assert_eq!(outer.depth(), MAX_SEGMENT_DEPTH);
        assert_eq!(outer.layer_count(), want, "{levels} tầng, sau kẹp");
        assert_eq!(outer.layer_depth(), levels, "{levels} tầng, sau kẹp");
        let Some(Primitive::Segment(segment)) = outer.iter().next() else {
            panic!("segment ngoài");
        };
        assert_eq!(segment.content().layer_count(), want, "list đã kẹp");
        assert_eq!(segment.content().too_deep(), 0);
    }
}

/// 2.3 (b2): đo `size_of::<Primitive>()` sau khi thêm `Layer`, cùng cỡ từng biến thể (dòng `MEASURED`, chỉ in; số so
/// với b0 ghi trong PR b2).
#[test]
fn primitive_size_after_layer_report() {
    use std::mem::size_of;
    eprintln!(
        "MEASURED size_of: Primitive {} B; Rect {} B, Text {} B, Viewport {} B, Clip {} B, Segment {} B, Path {} B, Layer {} B",
        size_of::<Primitive>(),
        size_of::<RectPrimitive>(),
        size_of::<TextPrimitive>(),
        size_of::<ViewportPrimitive>(),
        size_of::<ClipGroup>(),
        size_of::<SegmentPrimitive>(),
        size_of::<PathPrimitive>(),
        size_of::<LayerPrimitive>(),
    );
}

/// Ô 3D nằm thẳng trong `Primitive` (chữ ký đã duyệt, `changes/WP-3D.md` mục 9) nên cỡ của nó là cỡ của mọi lệnh 2D: 128 B
/// trên 64 bit. Thêm trường cho cảnh mà vượt số này là đổi giá của mọi danh sách.
#[cfg(target_pointer_width = "64")]
#[test]
fn a_3d_cell_keeps_every_command_within_128_bytes() {
    let (scene, any) = (
        std::mem::size_of::<crate::graphics::Scene3dPrimitive>(),
        std::mem::size_of::<Primitive>(),
    );
    assert!(any <= 128, "Primitive {any} B, Scene3dPrimitive {scene} B");
}
