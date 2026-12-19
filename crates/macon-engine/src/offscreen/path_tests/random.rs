//! Ngẫu nhiên GPU của path (WP-PATH b7, `changes/WP-PATH.md` 6.4, 6.1, 3.14, 3.15): bộ sinh tất định, Oracle 1 và bộ
//! đếm trong khung trên GPU, Oracle 2 và Oracle 4 trên CPU. Đặt trong thư viện vì Oracle 1 cần lưới của cache
//! (`Path::fill_mesh`/`stroke_mesh`, `pub(crate)`) và tham chiếu `cfg(test)` (`graphics::path_ref`): test tích hợp ở
//! `tests/offscreen/` không thấy chúng. Phần chỉ cần API công khai (Oracle 3 ngoài miền) nằm ở
//! `tests/offscreen/path_random.rs`.
//!
//! **Bộ sinh** (hạt giống [`SEED`]; mỗi ca có hạt riêng theo scale và chỉ số nên tái hiện được một mình): đa giác sao
//! `{n/k}` tự cắt; lỗ lồng hai chiều (đa giác hay vòng Bézier); chuỗi Bézier bậc 2/3; đoạn độ dài 0, điểm lặp, gập
//! ngược thẳng hàng, đường con một điểm xen kẽ; hình nhỏ hơn 1 px; đa giác và polyline; nét 0,1–40 dp, mọi
//! `LineJoin`/`LineCap`, miter limit 1–50; `offset` lẻ; clip lồng 1–3 mức; màu đặc (đục và alpha) và gradient tuyến
//! tính/xuyên tâm; toạ độ đặt giữa hai nút snap; cụm 100–250 lớp alpha nhỏ; lớp có trường `StrokeStyle` công khai gán
//! NaN/∞/âm/0 hay `offset` tràn (phải bị bỏ và đếm). Toạ độ tới `MAX_PATH_COORD` với scale đẩy tới `MAX_PIXEL_COORD` (ca
//! `InvalidPath` có đếm) ở `tests/offscreen/path_random.rs`, vì chúng cần scale > 10 hay đích riêng.
//!
//! **Oracle 1** (G-1/G-2/G-4 của 6.1): mỗi scale 500 ca, 8 ca mỗi `render` (ô 32 dp), vẽ ở `Msaa::Off` (so tham chiếu 1
//! mẫu) và `Msaa::X4` (so tham chiếu 4 mẫu), [`AUTO_RENDERS`] lần vẽ đầu cũng ở `Msaa::Auto`. Tham chiếu là
//! `path_ref::Frame` của cùng lưới, vẽ cả khung theo thứ tự list (nét tràn sang ô khác không làm sai phép so). Loại:
//! pixel có mẫu không chắc (3.14), pixel gần điểm gián đoạn của gradient (G-4), và ở 4 mẫu trên adapter lọt scissor
//! (phép dò `KnownLeak`, WP-MSAA 3.9) hàng kề trên, cột kề trái của scissor của ca có clip; mọi loại đều đếm. In tỉ lệ
//! loại gộp, tỉ lệ lớn nhất của một ca và số pixel chỉ qua nhờ khoảng trộn. Không khẳng định gì về cách bộ raster làm
//! tròn ngoài mẫu chuẩn (tiền đề 3.14 dò trên chính device trước khi so).
//!
//! **Cắt theo khối cắt** (3.14, b7 fix1): trước khi so, phép dò [`leaving::clipping_on`] vẽ tam giác có đỉnh ngoài đích
//! trên chính device và chọn mô hình tham chiếu khớp (`path_ref::Clipping`): llvmpipe cắt tam giác theo viewport rồi
//! snap đỉnh mới, nên tham chiếu cắt như vậy. Không có ngoại lệ theo adapter: mọi pixel ngoài dung sai đều đỏ (G-1/G-2).
//!
//! **Oracle 3** (3.15) trong khung: mỗi `render` cộng `paths_dropped` đúng số lớp sai của list, các bộ đếm khác 0.
//!
//! **Oracle 2 và 4** (CPU, cùng bộ sinh, `offset = 0`): số vòng quấn và khoảng cách tới đường tâm làm phẳng ở `τ_o`
//! theo đúng khoảng an toàn của 6.4; lưới tô bội ≤ 1; lưới nét: in phần trăm mẫu bội > 1.
//!
//! Tái hiện một ca: `MACON_PATH_RANDOM_CASE=<scale>:<ca>` (scale là chỉ số trong `golden_cpu::SCALES`) với test
//! [`random_selected_case`] chỉ vẽ ca đó, ở đúng ô và đích của nó; bốn test theo scale luôn chạy đủ mọi ca, có đặt biến
//! hay không. Test in lệnh đầy đủ khi đỏ.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::f64::consts::TAU;
use std::sync::{LazyLock, Mutex};

use super::*;
use crate::display_list::{ClipGroup, ClipShape};
use crate::gpu::MSAA_SAMPLES;
use crate::gpu::msaa_probe_tests::sample_positions_on;
use crate::gpu::msaa_probe_tests::scissor_probe::Verdict;
use crate::graphics::gradient::{Paint, RadialGradient};
use crate::graphics::path::{LineCap, LineJoin};
use crate::offscreen::msaa_budget_tests::START;
use crate::offscreen::msaa_tests::probe;

mod generator;
mod leaving;
mod reference;

use generator::*;
use reference::*;
// Che hàm `reference` cùng tên của `path_tests` (cả hai đến qua glob).
use reference::reference;

/// Hạt giống của bộ sinh (in ở đầu mỗi test và trong mọi thông báo đỏ).
pub(super) const SEED: u64 = 0x5eed_b007_0064_2000;
/// Số ca mỗi scale (4 scale × 500 = 2.000 ca, mỗi ca vẽ ở `Off` và ở `X4`).
const CASES_PER_SCALE: usize = 500;
/// Cạnh ô của một ca (dp).
const TILE: f32 = 32.0;
/// Lề trong ô của điểm sinh ra (dp).
const MARGIN: f64 = 3.0;
const COLS: usize = 4;
const ROWS: usize = 2;
/// Số ca mỗi `render` (một bit mỗi ca trong mặt nạ chủ pixel `u8`).
const PER_RENDER: usize = COLS * ROWS;
const CANVAS: Size = Size::new(TILE * COLS as f32, TILE * ROWS as f32);
/// Số lần vẽ đầu của mỗi scale cũng vẽ ở `Msaa::Auto` (tập con: 64 ca mỗi scale).
const AUTO_RENDERS: usize = 8;
/// `τ_o` của Oracle 2 (6.4), px.
const ORACLE_TOLERANCE: f64 = 0.01;
/// Số mẫu Oracle 2 bốc ngẫu nhiên mỗi lưới (80 % ở 4 mẫu chuẩn, 20 % ở tâm).
const ORACLE_SAMPLES: usize = 300;
/// Biến môi trường chọn một ca: `<chỉ số scale>:<chỉ số ca>`, vd. `2:317`.
const ONLY_ENV: &str = "MACON_PATH_RANDOM_CASE";
/// Phần trăm ca tối thiểu có pixel mực được so ở mỗi chế độ (chặn test xanh vì không vẽ gì).
const MIN_INKED_PERCENT: usize = 85;
/// Mỗi `CLUSTER_EVERY` ca có một cụm lớp mờ (ca có chỉ số `≡ 25`): mỗi bản sao là một lần `Frame::draw` cả khung, phần
/// tốn nhất của tham chiếu.
const CLUSTER_EVERY: usize = 100;
/// Số lớp của một cụm.
const CLUSTER_COPIES: std::ops::RangeInclusive<usize> = 100..=250;
/// Số dòng chi tiết tối đa khi đỏ.
const DETAIL_LINES: usize = 60;
/// Số pixel đỏ tối đa được phân loại (khoảng cách tới cạnh biên, đắt) mỗi scale; pixel đỏ sau đó vẫn đỏ, chỉ không phân
/// loại. Giữ test đỏ nhanh (dưới hạn watchdog, có thông báo) khi lỗi thô làm đỏ hàng trăm nghìn pixel; lượt xanh có 0
/// pixel đỏ.
const CLASSIFY_LIMIT: usize = 2_000;
/// Số pixel đỏ tối đa được in chi tiết ([`dump`], đắt: dựng lại ảnh, khoảng trộn, độ phủ và cạnh của mọi lớp) khi chạy
/// một ca ([`ONLY_ENV`]); pixel đỏ sau đó vẫn đỏ và vẫn được phân loại trong [`CLASSIFY_LIMIT`].
const DUMP_LIMIT: usize = 20;

// -------------------------------------------------------------- Oracle 1: chạy một scale

/// Ba chế độ của Oracle 1, theo thứ tự cột của [`Tally`].
const MODES: [Msaa; 3] = [Msaa::Off, Msaa::X4, Msaa::Auto];

/// Số liệu gộp của một chế độ.
#[derive(Debug, Default, Clone)]
struct Tally {
    renders: usize,
    cases: usize,
    /// Ca có ít nhất một pixel mực (phủ trong scissor) được so.
    inked: usize,
    pixels: usize,
    compared: usize,
    excluded: usize,
    uncertain_px: usize,
    gradient_px: usize,
    leak_px: usize,
    /// Pixel có mẫu cách cạnh biên ≤ 1 px (`Comparison::near`).
    near_px: usize,
    /// Mẫu không chắc và mẫu cách cạnh biên ≤ 1 px, gộp (`Frame::uncertain_counts`).
    uncertain_samples: usize,
    near_samples: usize,
    interval_only: usize,
    failures: usize,
    /// Pixel đỏ theo cạnh biên gần nhất: `[< 1 nút, cạnh ra ngoài đích; < 1 nút, cạnh trong đích; ≥ 1 nút]`.
    classes: [usize; 3],
    /// Tỉ lệ mẫu không chắc lớn nhất của một ca: `(không chắc, gần cạnh, scale, ca)`.
    worst: (usize, usize, usize, usize),
}

impl Tally {
    fn add(&mut self, o: &Tally) {
        self.renders += o.renders;
        self.cases += o.cases;
        self.inked += o.inked;
        self.pixels += o.pixels;
        self.compared += o.compared;
        self.excluded += o.excluded;
        self.uncertain_px += o.uncertain_px;
        self.gradient_px += o.gradient_px;
        self.leak_px += o.leak_px;
        self.near_px += o.near_px;
        self.uncertain_samples += o.uncertain_samples;
        self.near_samples += o.near_samples;
        self.interval_only += o.interval_only;
        self.failures += o.failures;
        for (a, b) in self.classes.iter_mut().zip(o.classes) {
            *a += b;
        }
        self.note_case(o.worst);
    }

    /// Ghi tỉ lệ của một ca nếu lớn hơn tỉ lệ lớn nhất đã có.
    fn note_case(&mut self, (bad, near, scale, case): (usize, usize, usize, usize)) {
        let (b0, n0, ..) = self.worst;
        // bad / near > b0 / n0, so bằng số nguyên; ca không có mẫu gần cạnh không tính.
        if near > 0 && (n0 == 0 || bad * n0 > b0 * near) {
            self.worst = (bad, near, scale, case);
        }
    }

    fn line(&self, what: &str) -> String {
        let pct = |a: usize, b: usize| 100.0 * a as f64 / b.max(1) as f64;
        let (wb, wn, ws, wc) = self.worst;
        format!(
            "MEASURED path-random {what} seed=0x{SEED:x} renders={} cases={} inked={} pixels={} compared={} \
             excluded={} ({:.3} %; uncertain={} gradient={} leak={}) near_px={} uncertain_samples={}/{} ({:.3} %) \
             worst_case={wb}/{wn} ({:.3} %, {}:{wc}) interval_only={} failures={} \
             failure_classes(near_edge_leaving_target,near_edge_inside,far)={:?}",
            self.renders,
            self.cases,
            self.inked,
            self.pixels,
            self.compared,
            self.excluded,
            pct(self.excluded, self.pixels),
            self.uncertain_px,
            self.gradient_px,
            self.leak_px,
            self.near_px,
            self.uncertain_samples,
            self.near_samples,
            pct(self.uncertain_samples, self.near_samples),
            pct(wb, wn),
            ws,
            self.interval_only,
            self.failures,
            self.classes
        )
    }
}

/// Gộp của các test theo scale: in dòng tổng khi đủ bốn scale (một lượt chạy cả bộ).
static TOTALS: LazyLock<Mutex<(usize, [Tally; 3])>> =
    LazyLock::new(|| Mutex::new((0, [Tally::default(), Tally::default(), Tally::default()])));

fn renderer_at(msaa: Msaa) -> Option<OffscreenRenderer> {
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_msaa(msaa);
    match OffscreenRenderer::new(config) {
        Ok(renderer) => Some(renderer),
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            eprintln!("SKIPPED: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

/// Tiền đề 1 của 3.14 trên device của `r` (như `path_msaa_tests`): vị trí 4 mẫu là tập bảng chuẩn, nếu không thì đỏ
/// trước mọi phép so 4 mẫu.
fn require_standard_positions(r: &OffscreenRenderer, msaa: Msaa) {
    let found = {
        let _gpu = crate::gpu::lock_gpu();
        sample_positions_on(&r.gpu.core.device, &r.gpu.core.queue, r.adapter_name())
    };
    let standard = golden_cpu::standard_positions_match(found);
    eprintln!(
        "MEASURED path-random-positions msaa={msaa:?} adapter=\"{}\" positions={found:?} unit=1/16 standard={}",
        r.adapter_name(),
        if standard { "yes" } else { "no" }
    );
    assert!(
        standard,
        "{msaa:?} trên \"{}\": vị trí 4 mẫu {found:?} khác bảng chuẩn {:?}: tiền đề 3.14 không đạt, không so G-1",
        r.adapter_name(),
        golden_cpu::STANDARD_POSITIONS
    );
}

/// Phép dò scissor 4 mẫu trên device của `r` (WP-MSAA 3.9): `true` khi thấy kiểu lọt đã biết, `false` khi sạch;
/// kiểu lạ là đỏ.
fn scissor_leaks(r: &OffscreenRenderer, msaa: Msaa) -> bool {
    match probe(r).0 {
        Verdict::Clean => false,
        Verdict::KnownLeak => true,
        Verdict::Other(detail) => panic!(
            "{msaa:?} trên \"{}\": scissor 4 mẫu lệch kiểu lạ: {detail}",
            r.adapter_name()
        ),
    }
}

/// `(paths_dropped, over_budget, effects_skipped, effects_degraded, paths_deferred)` cộng dồn của `r`.
fn counters(r: &OffscreenRenderer) -> [u64; 5] {
    let d = r.resource_stats().diagnostics;
    [
        d.paths_dropped,
        d.over_budget,
        d.effects_skipped,
        d.effects_degraded,
        d.paths_deferred,
    ]
}

/// Vẽ `list` lên `CANVAS` ở `scale`, đồng hồ đứng yên (không thời gian thật).
fn draw_list(r: &mut OffscreenRenderer, list: &DisplayList, scale: f32) -> Image {
    let (image, _) = r.render_attempt(
        1,
        crate::profile::ProfileLevel::Counters,
        list,
        CANVAS,
        scale,
        BACKGROUND,
        None,
        &|| *START,
    );
    // Oracle 3 (3.15): lớp sai chỉ bị bỏ và đếm, không thành lỗi khung.
    assert!(
        image.is_ok(),
        "render phải Ok (lớp sai không phải lỗi khung): {:?}",
        image.as_ref().err()
    );
    image.expect("đã kiểm ở trên")
}

/// Khoảng cách nhỏ nhất (nút 1/256 px) từ một mẫu của pixel `(x, y)` tới cạnh biên của các lớp **góp được màu vào
/// pixel**: `(cạnh có đầu mút ngoài đích, cạnh nằm trong đích)`. Lớp có scissor rỗng hay không chứa pixel bị bỏ qua, như
/// [`reference`] (nguồn ngoài scissor trong suốt). Chỉ để phân loại pixel đỏ.
fn nearest_boundary(placed: &[Placed], target: Target, mode: Mode, x: u32, y: u32) -> (f64, f64) {
    let (w, h) = (
        i64::from(target.width) * path_ref::NODES,
        i64::from(target.height) * path_ref::NODES,
    );
    let outside = |v: [i64; 2]| v[0] < 0 || v[1] < 0 || v[0] > w || v[1] > h;
    let mut best = (f64::INFINITY, f64::INFINITY);
    let (px, py) = (i64::from(x), i64::from(y));
    for p in placed.iter().filter(|p| {
        p.scissor
            .is_some_and(|s| s[0] <= px && px < s[2] && s[1] <= py && py < s[3])
    }) {
        let v = p.raster.vertices();
        for e in p
            .raster
            .edges()
            .iter()
            .filter(|e| e.kind != path_ref::EdgeKind::Interior)
        {
            let (a, b) = (v[e.a as usize], v[e.b as usize]);
            for o in mode.offsets() {
                let q = [
                    (i64::from(x) * path_ref::NODES + o[0]) as f64,
                    (i64::from(y) * path_ref::NODES + o[1]) as f64,
                ];
                let d = segment_distance(q, a.map(|c| c as f64), b.map(|c| c as f64));
                if outside(a) || outside(b) {
                    best.0 = best.0.min(d);
                } else {
                    best.1 = best.1.min(d);
                }
            }
        }
    }
    best
}

/// Ca (trong `chunk`) có ô chứa pixel `(x, y)` ở `scale`.
fn tile_case(chunk: &[usize], x: u32, y: u32, scale: f32) -> Option<usize> {
    let col = ((f64::from(x) + 0.5) / f64::from(scale) / f64::from(TILE)) as usize;
    let row = ((f64::from(y) + 0.5) / f64::from(scale) / f64::from(TILE)) as usize;
    let slot = row.min(ROWS - 1) * COLS + col.min(COLS - 1);
    chunk.iter().copied().find(|&i| i % PER_RENDER == slot)
}

/// In chi tiết một pixel đỏ khi chạy một ca ([`ONLY_ENV`]): lân cận 3×3 của GPU và tham chiếu, khoảng trộn, mẫu không
/// chắc, số lần trộn hiệu lực, mặt nạ gradient và số mẫu mỗi lớp phủ.
fn dump(reference: &Reference, placed: &[Placed], gpu: &[[u8; 4]], x: u32, y: u32) {
    let width = reference.width;
    let height = gpu.len() / width;
    let image = reference.frame.image();
    let (lo, hi) = reference.frame.bounds();
    let n = reference.mode.count();
    eprintln!("--- pixel ({x}, {y}) {}", reference.mode.name());
    for dy in -1_i64..=1 {
        let yy = i64::from(y) + dy;
        if !(0..height as i64).contains(&yy) {
            continue;
        }
        let mut row = String::new();
        for dx in -1_i64..=1 {
            let xx = i64::from(x) + dx;
            if !(0..width as i64).contains(&xx) {
                continue;
            }
            let i = yy as usize * width + xx as usize;
            row += &format!(
                " [{xx},{yy}] gpu {:?} ref {:?} lo {:?} hi {:?} unsure {} blends {:?} grad {};",
                gpu[i],
                image[i],
                lo[i],
                hi[i],
                reference.frame.pixel_uncertain(xx as u32, yy as u32),
                &reference.blends[i * n..(i + 1) * n],
                reference.gradient[i]
            );
        }
        eprintln!("{row}");
    }
    for (k, p) in placed.iter().enumerate() {
        let mut cover = vec![0_u16; n];
        p.raster.for_each_cover(reference.mode, |_, px, py, s| {
            if px == x && py == y {
                cover[s] += 1;
            }
        });
        let mut near = vec![0_u16; 9];
        p.raster.for_each_cover(reference.mode, |_, px, py, _| {
            let (dx, dy) = (i64::from(px) - i64::from(x), i64::from(py) - i64::from(y));
            if dx.abs() <= 1 && dy.abs() <= 1 {
                near[((dy + 1) * 3 + dx + 1) as usize] += 1;
            }
        });
        eprintln!(
            "  lớp {k} (ô {}): mẫu phủ pixel {cover:?}, mẫu phủ 3×3 {near:?}, scissor {:?}, đỉnh không chắc {}, \
             r {:.6} px",
            p.slot,
            p.scissor,
            p.raster.any_unsure(),
            p.raster.max_reach_px()
        );
        // Cạnh cách một mẫu của pixel dưới 1/8 px (đơn vị nút 1/256 px).
        let v = p.raster.vertices();
        for e in p.raster.edges() {
            let (a, b) = (v[e.a as usize], v[e.b as usize]);
            for (s, o) in reference.mode.offsets().iter().enumerate() {
                let q = [
                    (i64::from(x) * path_ref::NODES + o[0]) as f64,
                    (i64::from(y) * path_ref::NODES + o[1]) as f64,
                ];
                let d = segment_distance(q, a.map(|c| c as f64), b.map(|c| c as f64));
                if d < path_ref::NODES as f64 / 8.0 {
                    eprintln!(
                        "    mẫu {s}: cạnh {}-{} {:?} {a:?}→{b:?} (nút), cách {d:.3} nút",
                        e.a, e.b, e.kind
                    );
                }
            }
        }
    }
}

/// Tên test chạy một ca do [`ONLY_ENV`] chọn.
const SELECTED_TEST: &str = "random_selected_case";

/// Lệnh tái hiện một ca (test [`random_selected_case`]).
fn repro(scale_index: usize, index: usize) -> String {
    format!(
        "MACON_REQUIRE_GPU=1 {ONLY_ENV}={scale_index}:{index} cargo test -p macon-engine --lib --locked -- \
         offscreen::path_tests::random::{SELECTED_TEST} --exact --nocapture"
    )
}

/// Chỉ số ca của lô `chunk` được vẽ: cả lô, hay chỉ ca `selected` nếu nó thuộc lô.
fn drawn_cases(chunk: &[usize], selected: Option<usize>) -> Vec<usize> {
    chunk
        .iter()
        .copied()
        .filter(|&i| selected.is_none_or(|c| c == i))
        .collect()
}

/// Nơi cần tái hiện khi Oracle 1 đỏ.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Culprit {
    /// Đúng một ca: ca phủ (hay có ô chứa) pixel đỏ, hoặc ca duy nhất của lần vẽ có lỗi.
    Case(usize),
    /// Lỗi của cả một lần vẽ nhiều ca (bộ đếm, số mẫu của pass): chưa biết ca nào gây ra.
    Render(Vec<usize>),
}

/// Nơi gây lỗi của cả một lần vẽ đã vẽ các ca `drawn` (review pathb7-r2 mục 5: không phải ca đầu của lô trước khi lọc).
fn render_culprit(drawn: &[usize]) -> Culprit {
    match drawn {
        [c] => Culprit::Case(*c),
        _ => Culprit::Render(drawn.to_vec()),
    }
}

/// Phần "tái hiện" của thông báo đỏ ở scale thứ `scale_index`: mô tả và lệnh của ca gây lỗi; với lỗi của cả một lần vẽ
/// nhiều ca, lệnh của từng ca trong lần vẽ đó.
fn reproduce(scale_index: usize, culprit: Option<&Culprit>) -> String {
    match culprit {
        Some(Culprit::Case(c)) => format!(
            "ca đầu tiên: {}\ntái hiện: {}",
            generate(scale_index, *c).describe(),
            repro(scale_index, *c)
        ),
        Some(Culprit::Render(cases)) => format!(
            "lỗi đầu tiên thuộc một lần vẽ gồm các ca {cases:?}, chưa xác định ca: tái hiện từng ca:\n{}",
            cases
                .iter()
                .map(|&c| repro(scale_index, c))
                .collect::<Vec<_>>()
                .join("\n")
        ),
        None => "không xác định được ca gây lỗi".to_owned(),
    }
}

/// Oracle 1 và bộ đếm trong khung (Oracle 3) của scale thứ `scale_index` (một test mỗi scale để thư viện chạy song song
/// phần CPU; khoá GPU tuần tự hoá phần vẽ). `selected`: chỉ vẽ ca này ([`random_selected_case`]); `None`: mọi ca.
fn run_scale(scale_index: usize, test: &str, selected: Option<usize>) {
    let _watchdog = crate::gpu::test_watchdog();
    // Chỉ để in thời gian chạy; không quyết định gì theo nó.
    let started = Instant::now();
    let (scale, name) = golden_cpu::SCALES[scale_index];
    let mut renderers = Vec::new();
    for msaa in MODES {
        let Some(r) = renderer_at(msaa) else { return };
        renderers.push(r);
    }
    require_standard_positions(&renderers[1], Msaa::X4);
    require_standard_positions(&renderers[2], Msaa::Auto);
    // Tiền đề mới của 3.14 (b7 fix1): adapter cắt tam giác theo khối cắt hay không, dò trên chính device.
    let clipping = leaving::clipping_on(&mut renderers);
    let leaks = [
        false,
        scissor_leaks(&renderers[1], Msaa::X4),
        scissor_leaks(&renderers[2], Msaa::Auto),
    ];
    eprintln!(
        "path-random {name}: seed 0x{SEED:x}, {CASES_PER_SCALE} ca, {PER_RENDER} ca mỗi render, adapter \"{}\", lọt \
         scissor X4 {} Auto {}",
        renderers[0].adapter_name(),
        leaks[1],
        leaks[2]
    );
    let mut tally: [Tally; 3] = Default::default();
    let mut problems: Vec<String> = Vec::new();
    let mut first_bad: Option<Culprit> = None;
    let (mut classified, mut unclassified, mut dumped) = (0_usize, 0_usize, 0_usize);
    // Thời gian (giây) của ba phần: vẽ GPU (gồm chờ khoá), dựng tham chiếu, so.
    let mut seconds = [0.0_f64; 3];
    let indices: Vec<usize> = (0..CASES_PER_SCALE).collect();
    for (render, chunk) in indices.chunks(PER_RENDER).enumerate() {
        let drawn = drawn_cases(chunk, selected);
        if drawn.is_empty() {
            continue;
        }
        let cases: Vec<Case> = drawn.iter().map(|&i| generate(scale_index, i)).collect();
        if selected.is_some() {
            eprintln!("{}", cases[0].describe());
        }
        let list = batch_list(&cases);
        let dropped: u64 = cases.iter().map(Case::invalid_layers).sum();
        let modes = if render < AUTO_RENDERS { 3 } else { 2 };
        let mut images = Vec::new();
        let phase = Instant::now();
        for (m, r) in renderers.iter_mut().enumerate().take(modes) {
            let before = counters(r);
            let image = draw_list(r, &list, scale);
            let after = counters(r);
            let delta: Vec<u64> = after.iter().zip(before).map(|(a, b)| a - b).collect();
            if delta != [dropped, 0, 0, 0, 0] {
                problems.push(format!(
                    "{name} {:?} render {render}: bộ đếm (dropped, over_budget, effects_skipped, degraded, \
                     deferred) {delta:?}, mong đợi [{dropped}, 0, 0, 0, 0]; ca {drawn:?}",
                    MODES[m]
                ));
                first_bad.get_or_insert_with(|| render_culprit(&drawn));
            }
            let samples = if m == 0 { 1 } else { MSAA_SAMPLES };
            if r.gpu.drawn_samples != [samples] {
                problems.push(format!(
                    "{name} {:?} render {render}: số mẫu của pass {:?}, mong đợi [{samples}]; ca {drawn:?}",
                    MODES[m], r.gpu.drawn_samples
                ));
                first_bad.get_or_insert_with(|| render_culprit(&drawn));
            }
            images.push(image);
        }
        seconds[0] += phase.elapsed().as_secs_f64();
        let phase = Instant::now();
        let target = Target::new(images[0].width, images[0].height);
        let placed = place(&cases, scale, target, clipping);
        let scissors: Vec<[i64; 4]> = cases
            .iter()
            .filter(|c| !c.clips.is_empty())
            .filter_map(|c| scissor(&c.clips, scale, (target.width, target.height)))
            .collect();
        let zone = leak_zone(&scissors, (target.width, target.height));
        let clean = vec![false; target.pixels()];
        let references = [
            reference(&placed, scale, target, Mode::Aliased),
            reference(&placed, scale, target, Mode::Msaa4),
        ];
        seconds[1] += phase.elapsed().as_secs_f64();
        let phase = Instant::now();
        for (m, image) in images.iter().enumerate() {
            let refr = &references[usize::from(m > 0)];
            let leak = if leaks[m] { &zone } else { &clean };
            let judged = judge(refr, &pixels(image), leak);
            let t = &mut tally[m];
            t.renders += 1;
            t.cases += cases.len();
            t.pixels += target.pixels();
            t.compared += judged.comparison.compared;
            t.excluded += judged.comparison.excluded;
            t.near_px += judged.comparison.near;
            t.uncertain_px += judged.uncertain_px;
            t.gradient_px += judged.gradient_px;
            t.leak_px += judged.leak_px;
            t.interval_only += judged.interval_only;
            t.failures += judged.failures.len();
            let (bad, near) = refr.frame.uncertain_counts();
            t.uncertain_samples += bad;
            t.near_samples += near;
            let mut inked = [false; PER_RENDER];
            for (i, &owners) in refr.owners.iter().enumerate() {
                if owners != 0 && !judged.excluded[i] {
                    for (slot, hit) in inked.iter_mut().enumerate() {
                        *hit |= owners & (1 << slot) != 0;
                    }
                }
            }
            for case in &cases {
                t.inked += usize::from(inked[case.slot()]);
                let (bad, near) = refr.uncertain[case.slot()];
                t.note_case((bad, near, scale_index, case.index));
            }
            let image_pixels = pixels(image);
            for &(x, y, got, want) in &judged.failures {
                let owners = refr.owners[(y * target.width + x) as usize];
                let hit: Vec<usize> = cases
                    .iter()
                    .filter(|c| owners & (1 << c.slot()) != 0)
                    .map(|c| c.index)
                    .collect();
                // Không ca nào của tham chiếu phủ pixel: quy cho ca của ô chứa pixel.
                let tile = tile_case(&drawn, x, y, scale);
                match hit.first().or(tile.as_ref()) {
                    Some(&c) => first_bad.get_or_insert(Culprit::Case(c)),
                    None => first_bad.get_or_insert_with(|| render_culprit(&drawn)),
                };
                // Giới hạn kiểm trước mọi thao tác đắt (phân loại, `dump`): lỗi diện rộng vẫn đỏ nhanh, có thông báo.
                if classified == CLASSIFY_LIMIT {
                    unclassified += 1;
                    continue;
                }
                classified += 1;
                if selected.is_some() && dumped < DUMP_LIMIT {
                    dumped += 1;
                    dump(refr, &placed, &image_pixels, x, y);
                }
                let (leaving, inside) = nearest_boundary(&placed, target, refr.mode, x, y);
                let class = if leaving < 1.0 {
                    0
                } else if inside < 1.0 {
                    1
                } else {
                    2
                };
                t.classes[class] += 1;
                let line = format!(
                    "{name} {:?} render {render} ({x}, {y}): GPU {got:?}, tham chiếu {want:?}, ca phủ {hit:?} \
                     (ca của render {drawn:?}); cạnh biên gần nhất cách mẫu: ra ngoài đích {leaving:.3} nút, \
                     trong đích {inside:.3} nút",
                    MODES[m]
                );
                if problems.len() < DETAIL_LINES {
                    problems.push(line);
                } else {
                    problems.push(String::new());
                }
            }
        }
        seconds[2] += phase.elapsed().as_secs_f64();
    }
    if let Some(c) = selected {
        // Chạy một ca: phải đúng một ca được vẽ và so ở mỗi chế độ (`Auto` chỉ khi ca nằm trong các lần vẽ đầu).
        let auto = usize::from(c / PER_RENDER < AUTO_RENDERS);
        assert_eq!(
            [tally[0].cases, tally[1].cases, tally[2].cases],
            [1, 1, auto],
            "{ONLY_ENV}={scale_index}:{c}: số ca đã so (Off, X4, Auto)"
        );
    }
    if leaks[1] || leaks[2] {
        eprintln!(
            "SKIPPED-CAPABILITY: msaa-scissor-leak test=offscreen::path_tests::random::{test} \
             skipped=exact-path-clip-edge-at-4-samples adapter=\"{}\" probe_x4={} probe_auto={} excluded_px_x4={} \
             excluded_px_auto={} evidence: (1) probe ran in this run on the device of each renderer; (2) this line; \
             (3) only the row above and the column left of the scissor of cases with a clip are excluded, every other \
             pixel of those cases is compared at 4 samples; (4) the same cases are compared at 1 sample (Msaa::Off) \
             with no exclusion zone",
            renderers[0].adapter_name(),
            if leaks[1] { "known-leak" } else { "clean" },
            if leaks[2] { "known-leak" } else { "clean" },
            tally[1].leak_px,
            tally[2].leak_px
        );
    }
    for (m, t) in tally.iter().enumerate() {
        eprintln!("{}", t.line(&format!("scale={name} mode={:?}", MODES[m])));
    }
    eprintln!(
        "MEASURED path-random-time scale={name} seconds={:.1} (gồm chờ khoá GPU) gpu={:.1} reference={:.1} judge={:.1}",
        started.elapsed().as_secs_f64(),
        seconds[0],
        seconds[1],
        seconds[2]
    );
    if selected.is_none() {
        let mut totals = TOTALS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        totals.0 += 1;
        for (sum, t) in totals.1.iter_mut().zip(&tally) {
            sum.add(t);
        }
        if totals.0 == golden_cpu::SCALES.len() {
            for (m, t) in totals.1.iter().enumerate() {
                eprintln!("{}", t.line(&format!("scale=all mode={:?}", MODES[m])));
            }
        }
    }
    if unclassified > 0 {
        problems.insert(
            0,
            format!(
                "{unclassified} pixel đỏ không phân loại (quá {CLASSIFY_LIMIT} pixel đỏ ở scale này)"
            ),
        );
    }
    assert!(
        problems.is_empty(),
        "path-random {name} (seed 0x{SEED:x}): {} pixel ngoài dung sai, {} dòng lỗi (in tối đa {DETAIL_LINES}):\n{}\n{}",
        tally.iter().map(|t| t.failures).sum::<usize>(),
        problems.len(),
        problems
            .iter()
            .filter(|p| !p.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join("\n"),
        reproduce(scale_index, first_bad.as_ref())
    );
    if selected.is_none() {
        for (m, t) in tally.iter().enumerate().take(2) {
            assert!(
                t.inked * 100 >= t.cases * MIN_INKED_PERCENT,
                "{name} {:?}: chỉ {}/{} ca có pixel mực được so (seed 0x{SEED:x})",
                MODES[m],
                t.inked,
                t.cases
            );
        }
        assert_eq!(tally[0].cases, CASES_PER_SCALE, "{name}: số ca Off");
        assert_eq!(tally[1].cases, CASES_PER_SCALE, "{name}: số ca X4");
        assert!(tally[2].cases > 0, "{name}: tập con Auto");
    }
}

/// Oracle 1 của mọi ca ở scale thứ `scale_index` (test theo scale): [`ONLY_ENV`] không áp dụng ở đây (review pathb7-r2
/// mục 4: test của scale khác từng xanh mà không vẽ ca nào khi biến chọn ca của scale khác); có đặt thì chỉ nhắc test chạy
/// ca được chọn.
fn run_all_cases(scale_index: usize, test: &str) {
    if std::env::var_os(ONLY_ENV).is_some() {
        eprintln!(
            "path-random {}: {ONLY_ENV} chỉ áp dụng cho {SELECTED_TEST}; test này vẫn vẽ đủ {CASES_PER_SCALE} ca",
            golden_cpu::SCALES[scale_index].1
        );
    }
    run_scale(scale_index, test, None);
}

/// Oracle 1 (6.4): 500 ca ở 1x, vẽ ở `Off` và `X4` (tập con ở `Auto`), ảnh GPU = tham chiếu cùng lưới theo G-1/G-2/G-4;
/// bộ đếm của mỗi lần vẽ đúng lớp ca (3.15).
#[test]
fn random_paths_match_the_reference_at_1x() {
    run_all_cases(0, "random_paths_match_the_reference_at_1x");
}

/// Như [`random_paths_match_the_reference_at_1x`], ở 1,25x.
#[test]
fn random_paths_match_the_reference_at_1_25x() {
    run_all_cases(1, "random_paths_match_the_reference_at_1_25x");
}

/// Như [`random_paths_match_the_reference_at_1x`], ở 1,5x.
#[test]
fn random_paths_match_the_reference_at_1_5x() {
    run_all_cases(2, "random_paths_match_the_reference_at_1_5x");
}

/// Như [`random_paths_match_the_reference_at_1x`], ở 2x.
#[test]
fn random_paths_match_the_reference_at_2x() {
    run_all_cases(3, "random_paths_match_the_reference_at_2x");
}

/// Tái hiện một ca của Oracle 1: vẽ đúng ca do [`ONLY_ENV`] chọn (`<chỉ số scale>:<chỉ số ca>`), ở ô và đích của nó, và
/// khẳng định đã so đúng một ca ở mỗi chế độ. Không đặt biến thì không có gì để tái hiện: test không vẽ gì (bốn test theo
/// scale chạy mọi ca).
#[test]
fn random_selected_case() {
    let Some((scale_index, case)) = only_case() else {
        eprintln!("path-random: {ONLY_ENV} không đặt, không có ca nào để tái hiện");
        return;
    };
    run_scale(scale_index, SELECTED_TEST, Some(case));
}

// -------------------------------------------------------------- Oracle 2 và Oracle 4 (CPU)

/// Đường con đã làm phẳng của oracle (pixel `f64`).
struct Sub {
    points: Vec<[f64; 2]>,
    closed: bool,
}

impl Sub {
    /// Các đoạn; `close_all`: đóng ngầm cả đường con mở (luật tô).
    fn segments(&self, close_all: bool) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_ {
        let n = self.points.len();
        let closing = (self.closed || close_all) && n > 1;
        (0..n.saturating_sub(1))
            .map(|i| (self.points[i], self.points[i + 1]))
            .chain(closing.then(|| (self.points[n - 1], self.points[0])))
    }
}

fn norm(v: [f64; 2]) -> f64 {
    v[0].hypot(v[1])
}

fn second_difference(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    norm([a[0] - 2.0 * b[0] + c[0], a[1] - 2.0 * b[1] + c[1]])
}

/// Pixel của điểm dp: nhân `scale` bằng `f32` như `Path::prepare`.
fn to_pixel(p: [f32; 2], scale: f32) -> [f64; 2] {
    [f64::from(p[0] * scale), f64::from(p[1] * scale)]
}

/// Làm phẳng `segs` ở `scale` với sai số ≤ `tolerance` px (cận đạo hàm bậc hai, chia đều), độc lập với lyon.
fn flatten(segs: &[Seg], scale: f32, tolerance: f64) -> Vec<Sub> {
    let mut subs: Vec<Sub> = Vec::new();
    let mut last = [0.0; 2];
    for s in segs {
        match *s {
            Seg::Move(p) => {
                last = to_pixel(p, scale);
                subs.push(Sub {
                    points: vec![last],
                    closed: false,
                });
            }
            Seg::Line(p) => {
                last = to_pixel(p, scale);
                subs.last_mut().expect("move").points.push(last);
            }
            Seg::Quad(c, p) => {
                let (p0, p1, p2) = (last, to_pixel(c, scale), to_pixel(p, scale));
                let n = (second_difference(p0, p1, p2) / (4.0 * tolerance))
                    .sqrt()
                    .ceil()
                    .max(1.0) as usize;
                let sub = subs.last_mut().expect("move");
                for i in 1..=n {
                    let t = i as f64 / n as f64;
                    sub.points.push(lerp(lerp(p0, p1, t), lerp(p1, p2, t), t));
                }
                last = p2;
            }
            Seg::Cubic(c1, c2, p) => {
                let (p0, p1) = (last, to_pixel(c1, scale));
                let (p2, p3) = (to_pixel(c2, scale), to_pixel(p, scale));
                let m = second_difference(p0, p1, p2).max(second_difference(p1, p2, p3));
                let n = (6.0 * m / (8.0 * tolerance)).sqrt().ceil().max(1.0) as usize;
                let sub = subs.last_mut().expect("move");
                for i in 1..=n {
                    let t = i as f64 / n as f64;
                    let (a, b, c) = (lerp(p0, p1, t), lerp(p1, p2, t), lerp(p2, p3, t));
                    sub.points.push(lerp(lerp(a, b, t), lerp(b, c, t), t));
                }
                last = p3;
            }
            Seg::Close => {
                if let Some(sub) = subs.last_mut() {
                    sub.closed = true;
                    // Đoạn vẽ sau `close` bắt đầu lại từ điểm đầu của đường con vừa đóng (`PathBuilder`).
                    last = sub.points[0];
                }
            }
        }
    }
    subs
}

fn segment_distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (ax, ay) = (b[0] - a[0], b[1] - a[1]);
    let len2 = ax * ax + ay * ay;
    let t = if len2 > 0.0 {
        (((p[0] - a[0]) * ax + (p[1] - a[1]) * ay) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - t * ax).hypot(p[1] - a[1] - t * ay)
}

fn distance_to(subs: &[Sub], p: [f64; 2], close_all: bool) -> f64 {
    subs.iter()
        .flat_map(|sub| sub.segments(close_all))
        .map(|(a, b)| segment_distance(p, a, b))
        .fold(f64::INFINITY, f64::min)
}

/// Số vòng quấn của các đường con (đóng ngầm) quanh `p`.
fn winding(subs: &[Sub], p: [f64; 2]) -> i32 {
    let mut w = 0;
    for (a, b) in subs.iter().flat_map(|sub| sub.segments(true)) {
        let cross = (b[0] - a[0]) * (p[1] - a[1]) - (p[0] - a[0]) * (b[1] - a[1]);
        if a[1] <= p[1] {
            if b[1] > p[1] && cross > 0.0 {
                w += 1;
            }
        } else if b[1] <= p[1] && cross < 0.0 {
            w -= 1;
        }
    }
    w
}

/// Hộp bao `[x0, y0, x1, y1]` (pixel, `offset = 0`) của lưới và của các điểm path nới nửa bề rộng nét: lưới rỗng (hình
/// con) vẫn có vùng mẫu, và lưới thiếu tam giác vẫn bị so. Đích của Oracle 2 đi từ gốc tới góc dưới phải (phần toạ độ
/// âm không có mẫu để so).
fn layer_bounds(layer: &Layer, mesh: &Mesh, scale: f32) -> [f64; 4] {
    let reach = match layer.style {
        PathStyle::Stroke(s) => f64::from(s.width * scale),
        PathStyle::Fill(_) => 0.0,
    };
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut add = |p: [f64; 2], r: f64| {
        b = [
            b[0].min(p[0] - r),
            b[1].min(p[1] - r),
            b[2].max(p[0] + r),
            b[3].max(p[1] + r),
        ];
    };
    for p in &mesh.positions {
        add([f64::from(p[0]), f64::from(p[1])], 0.0);
    }
    for s in &layer.segs {
        match *s {
            Seg::Move(p) | Seg::Line(p) => add(to_pixel(p, scale), reach),
            Seg::Quad(c, p) => {
                add(to_pixel(c, scale), reach);
                add(to_pixel(p, scale), reach);
            }
            Seg::Cubic(c1, c2, p) => {
                add(to_pixel(c1, scale), reach);
                add(to_pixel(c2, scale), reach);
                add(to_pixel(p, scale), reach);
            }
            Seg::Close => {}
        }
    }
    b
}

/// Phán quyết của Oracle 2 cho một lớp (6.4): path làm phẳng ở `τ_o`, khoảng an toàn, vùng loại quanh đầu mút gốc (nét
/// không `Round/Round`, `w × miter_limit`) và quanh đường con độ dài 0 (`w`).
struct Judge {
    subs: Vec<Sub>,
    margin: f64,
    stroke: bool,
    rule: FillRule,
    round: bool,
    width: f64,
    reach: f64,
    corners: Vec<[f64; 2]>,
    dots: Vec<[f64; 2]>,
}

impl Judge {
    fn new(layer: &Layer, mesh: &Mesh, raster: &Raster, scale: f32) -> Self {
        let max_coord = mesh
            .positions
            .iter()
            .flatten()
            .fold(0.0_f32, |m, v| m.max(v.abs()));
        let rho = f64::from(max_coord) * 2.0_f64.powi(-23);
        let tol = f64::from(effective_tolerance(layer.path.pixel_extent(scale)));
        let (stroke, rule, width, miter) = match layer.style {
            PathStyle::Stroke(s) => (
                true,
                FillRule::NonZero,
                f64::from(s.width * scale),
                f64::from(s.miter_limit),
            ),
            PathStyle::Fill(rule) => (false, rule, 0.0, 0.0),
        };
        let margin =
            if stroke { 2.0 * tol } else { tol } + ORACLE_TOLERANCE + raster.max_reach_px() + rho;
        let subs = flatten(&layer.segs, scale, ORACLE_TOLERANCE);
        let dots = subs
            .iter()
            .filter(|s| s.points.len() > 1 && s.points.iter().all(|p| *p == s.points[0]))
            .map(|s| s.points[0])
            .collect();
        let corners = layer
            .segs
            .iter()
            .filter_map(|s| match *s {
                Seg::Move(p) | Seg::Line(p) | Seg::Quad(_, p) | Seg::Cubic(_, _, p) => {
                    Some(to_pixel(p, scale))
                }
                Seg::Close => None,
            })
            .collect();
        Self {
            subs,
            margin,
            stroke,
            rule,
            round: layer.round(),
            width,
            reach: width * miter,
            corners,
            dots,
        }
    }

    /// `None`: mẫu trong khoảng an toàn hay vùng loại (chỉ đếm). `Some((oracle nói trong, khoảng cách tới biên))`.
    fn verdict(&self, p: [f64; 2]) -> Option<(bool, f64)> {
        let within = |points: &[[f64; 2]], r: f64| {
            points.iter().any(|c| norm([p[0] - c[0], p[1] - c[1]]) <= r)
        };
        let (inside, distance) = if self.stroke {
            if (!self.round && within(&self.corners, self.reach)) || within(&self.dots, self.width)
            {
                return None;
            }
            let d = distance_to(&self.subs, p, false);
            (d <= self.width / 2.0, d - self.width / 2.0)
        } else {
            let w = winding(&self.subs, p);
            let inside = match self.rule {
                FillRule::NonZero => w != 0,
                FillRule::EvenOdd => w % 2 != 0,
            };
            (inside, distance_to(&self.subs, p, true))
        };
        (distance.abs() > self.margin).then_some((inside, distance))
    }
}

/// Danh tính một mẫu lệch của Oracle 2: `(chỉ số scale, ca, lớp, chế độ 0 Off / 1 X4, x, y, chỉ số mẫu, lưới phủ mẫu)`.
/// `lưới phủ = true`: lưới phủ mà oracle nói ngoài; `false`: oracle nói trong mà lưới không phủ.
type MismatchId = (usize, usize, usize, u8, u32, u32, usize, bool);

/// Mẫu lệch của Oracle 2.
struct Mismatch {
    id: MismatchId,
    round: bool,
    text: String,
}

/// Mẫu lệch đã biết của Oracle 2 trên nét `Round/Round` của bộ sinh b7, đo ở b7 (cùng phát hiện lyon của b1 fix1, chưa
/// sửa), theo danh tính từng mẫu ([`MismatchId`]), mỗi danh tính một lần. Đúng đa tập, không nới: một mẫu lệch mới, một
/// mẫu đã ghi biến mất, một danh tính lặp, hay một mẫu đổi chỗ trong cùng lớp và cùng chiều đều đỏ
/// ([`check_known_mismatches`]).
const KNOWN_ROUND_STROKE_MISMATCHES: [MismatchId; 22] = [
    (0, 419, 0, 1, 112, 17, 0, true),
    (0, 419, 0, 1, 112, 17, 2, true),
    (1, 45, 0, 1, 73, 52, 2, true),
    (1, 236, 0, 0, 24, 52, 0, true),
    (1, 236, 0, 1, 21, 46, 1, true),
    (1, 245, 0, 0, 44, 42, 0, true),
    (1, 245, 0, 0, 49, 38, 0, true),
    (1, 245, 0, 1, 86, 61, 1, true),
    (3, 4, 0, 0, 8, 79, 0, true),
    (3, 4, 0, 0, 17, 67, 0, true),
    (3, 4, 0, 1, 14, 66, 2, true),
    (3, 4, 0, 1, 15, 81, 3, true),
    (3, 4, 0, 1, 16, 68, 2, true),
    (3, 4, 0, 1, 16, 76, 0, true),
    (3, 4, 0, 1, 19, 73, 1, true),
    (3, 4, 0, 1, 19, 74, 2, true),
    (3, 4, 0, 1, 22, 75, 0, true),
    (3, 301, 0, 0, 100, 106, 0, true),
    (3, 301, 0, 1, 97, 106, 0, true),
    (3, 301, 0, 1, 98, 129, 0, true),
    (3, 301, 0, 1, 99, 106, 1, true),
    // Chiều ngược của phát hiện b1: mẫu cách biên −0,1218 px (khoảng an toàn 0,1156 px) mà lưới không phủ.
    (3, 375, 2, 1, 247, 41, 1, false),
];

/// So mẫu lệch `found` với `known` theo danh tính, như **đa tập** (không theo số lượng gộp): Oracle 2 bốc mẫu có hoàn
/// lại nên một danh tính có thể xuất hiện nhiều lần, và số lần đó là một phần của kết quả tất định. `Err` liệt kê mọi
/// danh tính có số lần khác nhau: `(danh tính, số lần tìm thấy, số lần đã ghi)`.
fn check_known_mismatches(found: &[MismatchId], known: &[MismatchId]) -> Result<(), String> {
    let mut counts = BTreeMap::<MismatchId, (usize, usize)>::new();
    for &id in found {
        counts.entry(id).or_default().0 += 1;
    }
    for &id in known {
        counts.entry(id).or_default().1 += 1;
    }
    let differ: Vec<(MismatchId, usize, usize)> = counts
        .into_iter()
        .filter(|(_, (f, k))| f != k)
        .map(|(id, (f, k))| (id, f, k))
        .collect();
    if differ.is_empty() {
        return Ok(());
    }
    Err(format!(
        "mẫu lệch Round/Round khác đa tập đã ghi ở {} danh tính (danh tính, số lần tìm thấy, số lần đã ghi): {differ:?}",
        differ.len()
    ))
}

/// Oracle 2 và Oracle 4 (6.4) trên mọi lớp hợp lệ của bộ sinh (4 scale × 500 ca, `offset = 0`, lưới của cache):
/// - Oracle 2: ngoài khoảng an toàn (tô `tol + τ_o + r + ρ`, nét `2·tol + τ_o + r + ρ`) lưới phủ mẫu ⇔ oracle nói
///   trong. Tô mọi luật và nét không `Round/Round` trên polyline (chỉ mẫu cách mọi đầu mút gốc hơn `w × miter_limit`)
///   khớp 100 %; nét không `Round/Round` có đường cong không so (như b1: mỗi bước làm phẳng là một chỗ nối). Nét
///   `Round/Round` lệch đúng tập [`KNOWN_ROUND_STROKE_MISMATCHES`] (phát hiện lyon đã ghi ở b1 fix1; không nới).
/// - Oracle 4: lưới tô bội ≤ 1 ở mọi mẫu (I-P8 ở `offset = 0`); lưới nét: in phần trăm mẫu bội > 1, không cổng.
#[test]
fn random_meshes_match_the_winding_oracle() {
    let started = Instant::now();
    let (mut compared, mut skipped, mut left_out, mut meshes) =
        (0_usize, 0_usize, 0_usize, 0_usize);
    let (mut stroke_covered, mut stroke_overlap, mut fill_covered) = (0_usize, 0_usize, 0_usize);
    let mut bad: Vec<Mismatch> = Vec::new();
    let mut overlaps: Vec<String> = Vec::new();
    for scale_index in 0..golden_cpu::SCALES.len() {
        let scale = golden_cpu::SCALES[scale_index].0;
        for index in 0..CASES_PER_SCALE {
            let case = generate(scale_index, index);
            let mut rng = Rng::new(case_seed(scale_index, index) ^ 0x0a1e_0a1e);
            for (li, layer) in case.layers.iter().enumerate().filter(|(_, l)| l.valid) {
                let mesh =
                    mesh_for(layer, scale).unwrap_or_else(|e| panic!("{e}: {}", case.describe()));
                let bounds = layer_bounds(layer, &mesh, scale);
                let target = Target::new(
                    bounds[2].max(1.0).ceil() as u32 + 2,
                    bounds[3].max(1.0).ceil() as u32 + 2,
                );
                let raster = Raster::from_mesh(&mesh, target);
                let mult = [
                    raster.multiplicity(Mode::Msaa4),
                    raster.multiplicity(Mode::Aliased),
                ];
                meshes += 1;
                let stroke = matches!(layer.style, PathStyle::Stroke(_));
                if stroke {
                    stroke_covered += mult[0].iter().filter(|&&m| m > 0).count();
                    stroke_overlap += mult[0].iter().filter(|&&m| m > 1).count();
                } else {
                    fill_covered += mult[0].iter().filter(|&&m| m > 0).count();
                    let over = mult
                        .each_ref()
                        .map(|m| m.iter().filter(|&&c| c > 1).count());
                    if over != [0, 0] {
                        overlaps.push(format!(
                            "{scale_index}:{index} lớp {li}: mẫu bội > 1 [X4, Off] {over:?}; {}",
                            case.describe()
                        ));
                    }
                }
                if stroke && !layer.round() && layer.curved() {
                    left_out += 1;
                    continue;
                }
                let judge = Judge::new(layer, &mesh, &raster, scale);
                // Mẫu trong hộp bao của lưới và của path (nới 2 px), trong đích.
                let clamp = |v: f64, hi: u32| (v.max(0.0) as u32).min(hi - 1);
                let (x0, x1) = (
                    clamp(bounds[0] - 2.0, target.width),
                    clamp(bounds[2] + 2.0, target.width),
                );
                let (y0, y1) = (
                    clamp(bounds[1] - 2.0, target.height),
                    clamp(bounds[3] + 2.0, target.height),
                );
                for _ in 0..ORACLE_SAMPLES {
                    let mode = if rng.chance(0.8) {
                        Mode::Msaa4
                    } else {
                        Mode::Aliased
                    };
                    let x = x0 + rng.below((x1 - x0 + 1) as usize) as u32;
                    let y = y0 + rng.below((y1 - y0 + 1) as usize) as u32;
                    let s = rng.below(mode.count());
                    let o = mode.offsets()[s];
                    let nodes = path_ref::NODES as f64;
                    let p = [
                        f64::from(x) + o[0] as f64 / nodes,
                        f64::from(y) + o[1] as f64 / nodes,
                    ];
                    let Some((inside, distance)) = judge.verdict(p) else {
                        skipped += 1;
                        continue;
                    };
                    compared += 1;
                    let m = mult[usize::from(mode == Mode::Aliased)]
                        [(y as usize * target.width as usize + x as usize) * mode.count() + s];
                    if (m > 0) != inside {
                        bad.push(Mismatch {
                            id: (
                                scale_index,
                                index,
                                li,
                                u8::from(mode == Mode::Msaa4),
                                x,
                                y,
                                s,
                                m > 0,
                            ),
                            round: layer.round(),
                            text: format!(
                                "{scale_index}:{index} lớp {li} {} ({x}, {y}) mẫu {s}: oracle {inside}, bội {m}, cách \
                                 biên {distance:.4} (khoảng {:.4}); {}",
                                mode.name(),
                                judge.margin,
                                case.describe()
                            ),
                        });
                    }
                }
            }
        }
    }
    let pct = |a: usize, b: usize| 100.0 * a as f64 / b.max(1) as f64;
    eprintln!(
        "MEASURED path-random-oracle2 seed=0x{SEED:x} meshes={meshes} compared={compared} skipped={skipped} \
         left_out_curved_non_round_strokes={left_out} mismatches={} seconds={:.1}",
        bad.len(),
        started.elapsed().as_secs_f64()
    );
    eprintln!(
        "MEASURED path-random-oracle4 fill_overlap_meshes={} fill_covered_x4={fill_covered} stroke_overlap_x4={stroke_overlap}/{stroke_covered} \
         ({:.3} %)",
        overlaps.len(),
        pct(stroke_overlap, stroke_covered)
    );
    let first = |list: &[&Mismatch]| {
        list.iter()
            .take(5)
            .map(|b| b.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    };
    let other: Vec<&Mismatch> = bad.iter().filter(|b| !b.round).collect();
    assert!(
        other.is_empty(),
        "seed 0x{SEED:x}: {} mẫu lệch ở tô hay nét không Round/Round:\n{}",
        other.len(),
        first(&other)
    );
    let round: Vec<&Mismatch> = bad.iter().filter(|b| b.round).collect();
    let mut found: Vec<MismatchId> = round.iter().map(|b| b.id).collect();
    found.sort_unstable();
    // Tóm tắt theo lớp và chiều (như b7), rồi danh tính đầy đủ.
    let mut per_layer = BTreeMap::<(usize, usize, usize), [usize; 2]>::new();
    for id in &found {
        per_layer.entry((id.0, id.1, id.2)).or_default()[usize::from(!id.7)] += 1;
    }
    eprintln!("MEASURED path-random-round-stroke-mismatches {per_layer:?}");
    eprintln!(
        "MEASURED path-random-round-stroke-mismatch-ids n={} {found:?}",
        found.len()
    );
    let holes: Vec<&Mismatch> = round.iter().copied().filter(|b| !b.id.7).collect();
    let verdict = check_known_mismatches(&found, &KNOWN_ROUND_STROKE_MISMATCHES);
    assert!(
        verdict.is_ok(),
        "seed 0x{SEED:x}: {}\n{}\nmẫu trong nét mà lưới không phủ:\n{}",
        verdict.as_ref().err().map_or("", String::as_str),
        first(&round),
        first(&holes)
    );
    assert!(
        overlaps.is_empty(),
        "seed 0x{SEED:x}: {} lưới tô có mẫu bội > 1 (I-P8 ở offset 0):\n{}",
        overlaps.len(),
        overlaps[..overlaps.len().min(5)].join("\n")
    );
    assert!(compared > 300_000, "{compared} mẫu so");
}

// -------------------------------------------------------------- hàm thuần của bộ ngẫu nhiên

/// Nhãn kiểu, nguồn màu và lượng tử của một lớp hợp lệ ở `scale`, tính từ lớp cuối cùng của ca (sau mọi biến đổi của bộ
/// sinh, vd. cụm lớp mờ ghi đè màu và bỏ gradient, bước đặt giữa hai nút snap dời điểm): không tin nhãn ghi lúc sinh.
/// "lattice": mọi toạ độ là bội của 0,5 dp ([`on_lattice`]); "half-snap": mọi toạ độ ở điểm giữa hai nút
/// ([`on_half_nodes`]).
fn layer_features(layer: &Layer, scale: f32) -> Vec<&'static str> {
    let mut out = Vec::new();
    if on_lattice(&layer.segs) {
        out.push("lattice");
    }
    if on_half_nodes(&layer.segs, scale) {
        out.push("half-snap");
    }
    match layer.style {
        PathStyle::Stroke(s) => {
            out.push("stroke");
            out.push(match s.join {
                LineJoin::Miter => "join-miter",
                LineJoin::Round => "join-round",
                _ => "join-bevel",
            });
            out.push(match s.cap {
                LineCap::Butt => "cap-butt",
                LineCap::Round => "cap-round",
                _ => "cap-square",
            });
            if s.width < 0.5 {
                out.push("stroke-thin");
            }
            if s.width > 30.0 {
                out.push("stroke-wide");
            }
            if s.miter_limit < 2.0 {
                out.push("miter-low");
            }
            if s.miter_limit > 40.0 {
                out.push("miter-high");
            }
        }
        PathStyle::Fill(FillRule::NonZero) => out.push("nonzero"),
        PathStyle::Fill(_) => out.push("evenodd"),
    }
    out.push(match &layer.paint {
        Some(Paint::Linear(_)) => "linear",
        Some(Paint::Radial(_)) => "radial",
        Some(_) => "solid-paint",
        None if layer.color.a >= 1.0 => "solid-opaque",
        None => "solid-alpha",
    });
    if layer.offset != pt(0.0, 0.0) {
        out.push("offset-odd");
    }
    out
}

/// Mọi điểm (đầu mút và điểm điều khiển) của `segs`.
fn seg_points(segs: &[Seg]) -> Vec<[f32; 2]> {
    segs.iter()
        .flat_map(|s| match *s {
            Seg::Move(p) | Seg::Line(p) => vec![p],
            Seg::Quad(c, p) => vec![c, p],
            Seg::Cubic(c1, c2, p) => vec![c1, c2, p],
            Seg::Close => Vec::new(),
        })
        .collect()
}

/// Mọi toạ độ của `segs` là bội của 0,5 dp (lưới của `local_point(.., true)`; gốc ô là bội của 32 dp).
fn on_lattice(segs: &[Seg]) -> bool {
    let points = seg_points(segs);
    !points.is_empty()
        && points
            .iter()
            .flatten()
            .all(|&v| (f64::from(v) * 2.0).fract() == 0.0)
}

/// Mọi toạ độ của `segs` nhân `scale` (`f32`, như `Path::prepare`) cách điểm giữa hai nút snap 1/256 px dưới 1/64 nút
/// (kết quả của `half_node`; sai số `f32` của nó dưới 0,01 nút ở toạ độ ≤ 256 px).
fn on_half_nodes(segs: &[Seg], scale: f32) -> bool {
    let points = seg_points(segs);
    !points.is_empty()
        && points.iter().flatten().all(|&v| {
            let f = (f64::from(v * scale) * 256.0).rem_euclid(1.0);
            (f - 0.5).abs() < 1.0 / 64.0
        })
}

/// Nhãn tính năng mà test phủ đếm cho `case`: nhãn của ca ghi lúc sinh, cộng nhãn của từng lớp hợp lệ cuối cùng
/// ([`layer_features`]).
fn counted_tags(case: &Case) -> Vec<&'static str> {
    let scale = golden_cpu::SCALES[case.scale_index].0;
    let layered = case
        .layers
        .iter()
        .filter(|l| l.valid)
        .flat_map(|l| layer_features(l, scale));
    case.tags.iter().copied().chain(layered).collect()
}

/// Bộ sinh phủ đủ danh sách của 6.4 trên 2.000 ca (mỗi tính năng ít nhất 10 lần; cụm lớp mờ có 100–250 lớp), và tất
/// định: cùng hạt cho cùng ca. Nhãn kiểu, nguồn màu và lượng tử đếm trên lớp cuối cùng ([`counted_tags`]): cụm lớp mờ
/// (màu đặc alpha nhỏ) không được đếm là gradient.
#[test]
fn random_generator_covers_the_6_4_list() {
    let mut tags = BTreeMap::<&str, usize>::new();
    let mut clusters = 0;
    for scale_index in 0..golden_cpu::SCALES.len() {
        for index in 0..CASES_PER_SCALE {
            let case = generate(scale_index, index);
            for t in counted_tags(&case) {
                *tags.entry(t).or_default() += 1;
            }
            if case.kind == Kind::Cluster {
                clusters += 1;
                assert!(
                    CLUSTER_COPIES.contains(&case.layers[0].copies),
                    "{}",
                    case.describe()
                );
                assert!(case.layers[0].color.a <= 0.03, "{}", case.describe());
            }
        }
    }
    eprintln!("MEASURED path-random-generator clusters={clusters} tags={tags:?}");
    for want in [
        "star",
        "holes",
        "holes-both-directions",
        "quad",
        "cubic",
        "zero-length",
        "repeated-point",
        "fold-back",
        "collinear-fold-back",
        "single-point-subpath",
        "tiny",
        "polygon",
        "polyline",
        "lattice",
        "stroke",
        "stroke-thin",
        "stroke-wide",
        "join-miter",
        "join-round",
        "join-bevel",
        "cap-butt",
        "cap-round",
        "cap-square",
        "miter-low",
        "miter-high",
        "nonzero",
        "evenodd",
        "offset-odd",
        "clip-1",
        "clip-2",
        "clip-3",
        "solid-opaque",
        "solid-alpha",
        "linear",
        "radial",
        "half-snap",
        "invalid-stroke",
        "invalid-offset",
    ] {
        let n = tags.get(want).copied().unwrap_or(0);
        assert!(n >= 10, "tính năng {want}: {n} lần");
    }
    assert_eq!(
        clusters,
        4 * CASES_PER_SCALE / CLUSTER_EVERY,
        "một cụm mỗi {CLUSTER_EVERY} ca"
    );
    let (a, b) = (generate(2, 317), generate(2, 317));
    assert_eq!(a.describe(), b.describe(), "cùng hạt, cùng ca");
    assert_ne!(a.describe(), generate(2, 318).describe());
}

/// Nhãn lượng tử chỉ được đếm cho lớp mà điểm cuối cùng thật sự nằm trên lưới đó (review pathb7-r2 mục 6): số nhãn
/// "lattice" của một ca bằng số lớp hợp lệ có mọi toạ độ là bội của 0,5 dp, số nhãn "half-snap" bằng số lớp hợp lệ có mọi
/// toạ độ ở điểm giữa hai nút. Hình không dùng lưới (sao, cụm, lỗ, hình nhỏ) và lớp đã dời về điểm giữa hai nút không được
/// đếm là "lattice".
#[test]
fn quantization_tags_match_the_final_points() {
    for scale_index in 0..golden_cpu::SCALES.len() {
        let scale = golden_cpu::SCALES[scale_index].0;
        for index in 0..CASES_PER_SCALE {
            let case = generate(scale_index, index);
            let tags = counted_tags(&case);
            let count = |want: &str| tags.iter().filter(|&&t| t == want).count();
            let valid = || case.layers.iter().filter(|l| l.valid);
            assert_eq!(
                count("lattice"),
                valid().filter(|l| on_lattice(&l.segs)).count(),
                "nhãn lattice: {}",
                case.describe()
            );
            assert_eq!(
                count("half-snap"),
                valid().filter(|l| on_half_nodes(&l.segs, scale)).count(),
                "nhãn half-snap: {}",
                case.describe()
            );
        }
    }
}

/// Cạnh của lớp bị clip (scissor rỗng hay không chứa pixel) không góp màu nên không phân loại pixel đỏ: chỉ lớp có
/// scissor chứa pixel được tính. Đối chứng: cùng lớp, scissor chứa pixel, cạnh cách mẫu dưới 1 nút.
#[test]
fn nearest_boundary_ignores_layers_clipped_away_from_the_pixel() {
    let target = Target::new(16, 16);
    // Cạnh biên dọc từ (x, −2) (ngoài đích) tới (x, 12), x = 4,5 + 1/1024 snap về 4,5: qua tâm pixel (4, 5).
    let x = 4.5 + 1.0 / 1024.0;
    let raster = Raster::from_pixels(&[[x, -2.0], [x, 12.0], [12.0, 12.0]], &[0, 1, 2], target);
    let layer = |scissor: Option<[i64; 4]>| Placed {
        slot: 0,
        raster: raster.clone(),
        color: Color::WHITE,
        paint: None,
        offset: pt(0.0, 0.0),
        copies: 1,
        scissor,
    };
    let near = |scissor| nearest_boundary(&[layer(scissor)], target, Mode::Aliased, 4, 5).0;
    assert!(
        near(Some([0, 0, 16, 16])) < 1.0,
        "đối chứng: cạnh ra ngoài đích cách mẫu < 1 nút"
    );
    assert_eq!(near(None), f64::INFINITY, "scissor rỗng: lớp không vẽ");
    assert_eq!(
        near(Some([8, 0, 16, 16])),
        f64::INFINITY,
        "scissor không chứa pixel"
    );
    assert_eq!(
        near(Some([0, 0, 16, 5])),
        f64::INFINITY,
        "scissor dừng ngay trên pixel"
    );
}

/// So mẫu lệch Oracle 2 theo danh tính: đổi một mẫu đã ghi bằng mẫu khác **cùng lớp, cùng chiều** (số lượng theo lớp và
/// chiều không đổi) vẫn đỏ; thêm, bớt một mẫu cũng đỏ; cùng tập khác thứ tự thì qua.
#[test]
fn known_mismatches_compare_identities_not_counts() {
    let known = [
        (1, 45, 0, 1, 10, 20, 2, true),
        (1, 45, 0, 1, 11, 20, 0, true),
        (3, 375, 2, 0, 40, 41, 0, false),
    ];
    let mut reordered = known;
    reordered.reverse();
    assert_eq!(check_known_mismatches(&reordered, &known), Ok(()));
    let mut swapped = known;
    swapped[0] = (1, 45, 0, 1, 12, 20, 2, true);
    assert!(
        check_known_mismatches(&swapped, &known).is_err(),
        "đổi chỗ cùng lớp, cùng chiều"
    );
    let mut moved = known;
    moved[1].6 = 3;
    assert!(
        check_known_mismatches(&moved, &known).is_err(),
        "đổi chỉ số mẫu"
    );
    assert!(
        check_known_mismatches(&known[..2], &known).is_err(),
        "thiếu một mẫu"
    );
    let extra = [known[0], known[1], known[2], (0, 1, 0, 0, 1, 1, 0, true)];
    assert!(
        check_known_mismatches(&extra, &known).is_err(),
        "thừa một mẫu"
    );
}

/// So đa tập (Oracle 2 bốc mẫu có hoàn lại nên một danh tính có thể lặp): khác số lần xuất hiện là lỗi, và thông báo nêu
/// danh tính cùng hai số lần (review pathb7-r2 mục 8: `[A, A]` so với `[A]` từng báo "thừa [], thiếu []").
#[test]
fn known_mismatches_report_count_differences() {
    let a = (1, 45, 0, 1, 10, 20, 2, true);
    let b = (3, 375, 2, 0, 40, 41, 0, false);
    // `Ok` thành chuỗi rỗng: phép `contains` dưới đây đỏ ở `assert!`.
    let twice = check_known_mismatches(&[a, a, b], &[a, b])
        .err()
        .unwrap_or_default();
    assert!(
        twice.contains(&format!("({a:?}, 2, 1)")),
        "A hai lần, đã ghi một lần: {twice:?}"
    );
    assert!(!twice.contains(&format!("{b:?}")), "B khớp số lần: {twice}");
    let once = check_known_mismatches(&[a], &[a, a])
        .err()
        .unwrap_or_default();
    assert!(
        once.contains(&format!("({a:?}, 1, 2)")),
        "A một lần, đã ghi hai lần: {once:?}"
    );
    assert_eq!(check_known_mismatches(&[b, a, a], &[a, b, a]), Ok(()));
}

/// [`ONLY_ENV`] ngoài miền hay sai dạng là lỗi, không phải "không chọn ca nào" (test chọn ca chạy rỗng).
#[test]
fn only_case_rejects_out_of_range_values() {
    assert_eq!(parse_only("1:66"), Ok((1, 66)));
    assert_eq!(parse_only(" 3 : 499 "), Ok((3, 499)));
    for bad in [
        "4:0", "0:500", "9:9", "abc", "1", "1:", ":2", "-1:3", "1:2:3",
    ] {
        assert!(parse_only(bad).is_err(), "{bad:?} phải bị từ chối");
    }
}

/// Lỗi của cả một lần vẽ quy về đúng các ca đã vẽ (review pathb7-r2 mục 5): chạy một ca thì là ca đó, không phải ca đầu
/// của lô trước khi lọc (`1:66` thuộc lô 64..72 từng hướng dẫn tái hiện `1:64`); chạy cả lô thì chưa biết ca nào, nên
/// phần tái hiện liệt kê lệnh của từng ca trong lô. Lệnh tái hiện gọi [`random_selected_case`]. Không GPU.
#[test]
fn render_failures_name_the_drawn_cases() {
    let chunk: Vec<usize> = (64..72).collect();
    let one = drawn_cases(&chunk, Some(66));
    assert_eq!(one, [66]);
    assert!(drawn_cases(&chunk, Some(3)).is_empty(), "ca ngoài lô");
    assert_eq!(drawn_cases(&chunk, None), chunk);
    assert_eq!(render_culprit(&one), Culprit::Case(66));
    let text = reproduce(1, Some(&render_culprit(&one)));
    assert!(text.contains(&format!("{ONLY_ENV}=1:66 ")), "{text}");
    assert!(
        text.contains(&format!("random::{SELECTED_TEST} --exact")),
        "{text}"
    );
    let batch = render_culprit(&chunk);
    assert_eq!(batch, Culprit::Render(chunk.clone()));
    let text = reproduce(1, Some(&batch));
    for c in &chunk {
        assert!(
            text.contains(&format!("{ONLY_ENV}=1:{c} ")),
            "ca {c}: {text}"
        );
    }
    assert!(!reproduce(1, None).contains(ONLY_ENV));
}

/// Biến chọn ca không đặt thì không chọn ca nào; đặt mà không phải Unicode thì là lỗi, không phải "không đặt" (review
/// pathb7-r2 mục 7); giá trị hợp lệ hay sai dạng như [`parse_only`].
#[test]
fn only_case_rejects_non_unicode_values() {
    use std::env::VarError;
    assert_eq!(only_from(Err(VarError::NotPresent)), Ok(None));
    let raw = std::ffi::OsString::from("1:66");
    assert!(
        only_from(Err(VarError::NotUnicode(raw))).is_err(),
        "giá trị không phải Unicode phải bị từ chối"
    );
    assert_eq!(only_from(Ok("1:66".to_owned())), Ok(Some((1, 66))));
    assert!(only_from(Ok("1:500".to_owned())).is_err());
}

/// Scissor của chuỗi clip theo quy tắc `PixelRect::from_clip` (gốc làm tròn, cỡ `ceil`), giao dần, cắt theo đích; rỗng
/// là `None`.
#[test]
fn scissor_rounds_like_the_renderer_and_intersects() {
    let r = |x: f32, y: f32, w: f32, h: f32| Rect::new(pt(x, y), Size::new(w, h));
    // 1,25x: gốc 3,3 × 1,25 = 4,125 → 4; cỡ 10,1 × 1,25 = 12,625 → 13.
    assert_eq!(
        scissor(&[r(3.3, 3.3, 10.1, 10.1)], 1.25, (160, 80)),
        Some([4, 4, 17, 17])
    );
    // Giao hai mức, rồi cắt theo đích.
    assert_eq!(
        scissor(
            &[r(0.0, 0.0, 20.0, 20.0), r(10.0, 5.0, 40.0, 40.0)],
            1.0,
            (16, 30)
        ),
        Some([10, 5, 16, 20])
    );
    assert_eq!(
        scissor(
            &[r(0.0, 0.0, 4.0, 4.0), r(5.0, 5.0, 4.0, 4.0)],
            1.0,
            (16, 16)
        ),
        None
    );
    assert_eq!(scissor(&[], 1.5, (12, 6)), Some([0, 0, 12, 6]));
}

/// Vùng trừ lọt scissor: hàng kề trên và cột kề trái (kể cả góc), trong đích.
#[test]
fn leak_zone_is_the_row_above_and_the_column_left() {
    let zone = leak_zone(&[[2, 1, 4, 3]], (5, 4));
    let marked: Vec<(usize, usize)> = zone
        .iter()
        .enumerate()
        .filter(|&(_, &z)| z)
        .map(|(i, _)| (i % 5, i / 5))
        .collect();
    assert_eq!(marked, [(1, 0), (2, 0), (3, 0), (1, 1), (1, 2)]);
    assert!(
        leak_zone(&[[0, 0, 5, 4]], (5, 4)).iter().all(|&z| !z),
        "ngoài đích không đánh dấu"
    );
}

/// Kiểm lại "chỉ qua nhờ khoảng trộn" bằng số lần trộn hiệu lực: `Frame` đếm lần vẽ trong suốt ngoài scissor là một
/// lần trộn; một pixel lệch quá 3/255 chỉ được nhận khi có mẫu nhận > 2 lần trộn THẬT. Không GPU.
///
/// Không dựng được ảnh mà phép so gốc (`Frame::compare`) nhận nhờ khoảng trộn trong khi số lần trộn thật ≤ 2: lần "trộn"
/// trong suốt ngoài scissor giữ nguyên `mid`/`lo`/`hi` (khoảng không rộng ra), và sau ≤ 2 lần trộn thật `lo`/`hi` cách
/// `mid` ≤ 2 mã nên khoảng ± 1 không vượt dung sai 3 (review pathb7-r2 mục 3: phần ngoài scissor dưới đây đã bị phép so gốc
/// từ chối). Vì vậy nhánh kiểm lại của [`judge`] được kiểm bằng dữ liệu tổng hợp: phép so gốc nhận pixel nhờ khoảng trộn
/// (khẳng định trước), rồi số lần trộn hiệu lực của pixel đó bị ghi đè còn [`path_ref::MAX_BLENDS_AT_TOLERANCE`].
#[test]
fn interval_acceptance_needs_real_blends() {
    let target = Target::new(8, 8);
    // 400 lớp mờ, nhưng scissor chỉ giữ cột 0..4: cột 4..8 không nhận lần trộn thật nào.
    let faint = || Placed {
        slot: 0,
        raster: Raster::from_pixels(
            &[[0.0, 0.0], [8.0, 0.0], [8.0, 8.0], [0.0, 8.0]],
            &[0, 1, 2, 0, 2, 3],
            target,
        ),
        color: Color::new(0.9, 0.5, 0.2, 0.01),
        paint: None,
        offset: pt(0.0, 0.0),
        copies: 400,
        scissor: Some([0, 0, 4, 8]),
    };
    let base = reference(&[faint()], 1.0, target, Mode::Aliased);
    let exact = base.frame.image();
    let (_, hi) = base.frame.bounds();
    let none = vec![false; target.pixels()];
    let positions = |j: &Judged| j.failures.iter().map(|f| (f.0, f.1)).collect::<Vec<_>>();
    // Trong scissor: một kênh ở cận khoảng trộn, lệch ảnh chính xác quá dung sai: nhận, `interval_only`.
    let centre = 4 * 8 + 1;
    let k = (0..3)
        .find(|&k| hi[centre][k] > exact[centre][k].saturating_add(path_ref::PIXEL_TOLERANCE))
        .expect("khoảng trộn rộng hơn dung sai sau 400 lớp");
    let mut image = exact.clone();
    image[centre][k] = hi[centre][k];
    let plain = base.frame.compare(&image);
    assert!(plain.failures.is_empty(), "phép so gốc: {plain:?}");
    assert_eq!(plain.interval_only, 1, "phép so gốc nhận nhờ khoảng trộn");
    let judged = judge(&base, &image, &none);
    assert!(judged.failures.is_empty(), "{:?}", judged.failures);
    assert_eq!(judged.interval_only, 1);
    // Cùng ảnh, nhưng số lần trộn hiệu lực của pixel đó (tổng hợp) chỉ còn 2: phép so gốc vẫn nhận (nó đọc số lần trộn
    // của `Frame`), `judge` phải đỏ.
    let mut forged = reference(&[faint()], 1.0, target, Mode::Aliased);
    forged.blends[centre] = path_ref::MAX_BLENDS_AT_TOLERANCE;
    let plain = forged.frame.compare(&image);
    assert!(plain.failures.is_empty(), "phép so gốc: {plain:?}");
    assert_eq!(plain.interval_only, 1, "phép so gốc nhận nhờ khoảng trộn");
    let judged = judge(&forged, &image, &none);
    assert_eq!(positions(&judged), [(1, 4)], "Frame: {plain:?}");
    assert_eq!(judged.interval_only, 0);
    // Ngoài scissor (cột 6): `Frame` đếm 400 lần trộn trong suốt nhưng khoảng trộn không rộng ra, nên phép so gốc đã từ
    // chối lệch 4 mã; `judge` giữ nguyên lỗi đó.
    let outside = 4 * 8 + 6;
    let mut image = exact.clone();
    image[outside][0] = image[outside][0].saturating_add(4);
    let plain = base.frame.compare(&image);
    assert_eq!(plain.failures.len(), 1, "phép so gốc: {plain:?}");
    assert_eq!(plain.interval_only, 0);
    let judged = judge(&base, &image, &none);
    assert_eq!(positions(&judged), [(6, 4)], "Frame: {plain:?}");
    assert_eq!(judged.interval_only, 0);
}

/// Mặt nạ mẫu không chắc của một lớp chỉ có hiệu lực trong scissor của lớp đó (review pathb7-r2, mục chặn): cạnh không
/// chắc của lớp A nằm ngoài scissor của A không được che lỗi của lớp B ở cùng pixel. Đối chứng: cùng A, scissor chứa
/// pixel, thì pixel có mẫu không chắc (bị loại). Không GPU.
#[test]
fn uncertain_edges_outside_the_layer_scissor_do_not_mask_other_layers() {
    let target = Target::new(16, 16);
    let (px, py) = (4_u32, 5_u32);
    let i = (py * target.width + px) as usize;
    let none = vec![false; target.pixels()];
    for mode in Mode::ALL {
        // Cạnh dọc của A đúng ở điểm giữa hai nút snap (đỉnh không chắc), cách một mẫu của pixel (4, 5) nửa nút: tâm
        // pixel ở `Off`, mẫu `(6, 2)/16` ở `X4`.
        let x = match mode {
            Mode::Aliased => 4.5,
            Mode::Msaa4 => 4.375,
        } + 1.0 / 512.0;
        let a = |scissor| Placed {
            slot: 0,
            raster: Raster::from_pixels(&[[x, -2.0], [x, 18.0], [12.0, 18.0]], &[0, 1, 2], target),
            color: Color::new(0.2, 0.4, 0.8, 1.0),
            paint: None,
            offset: pt(0.0, 0.0),
            copies: 1,
            scissor,
        };
        // B: lớp đục phủ cả đích, scissor cả đích, vẽ sau A.
        let b = || Placed {
            slot: 1,
            raster: Raster::from_pixels(
                &[[0.0, 0.0], [16.0, 0.0], [16.0, 16.0], [0.0, 16.0]],
                &[0, 1, 2, 0, 2, 3],
                target,
            ),
            color: Color::new(0.6, 0.3, 0.1, 1.0),
            paint: None,
            offset: pt(0.0, 0.0),
            copies: 1,
            scissor: Some([0, 0, 16, 16]),
        };
        let control = reference(&[a(Some([0, 0, 16, 16])), b()], 1.0, target, mode);
        assert!(
            control.frame.pixel_uncertain(px, py),
            "{}: đối chứng (scissor của A chứa pixel) phải có mẫu không chắc",
            mode.name()
        );
        // A chỉ vẽ ở cột 8..16: cạnh không chắc của A ở cột 4 nằm ngoài scissor của A, B phủ pixel.
        let r = reference(&[a(Some([8, 0, 16, 16])), b()], 1.0, target, mode);
        let mut image = r.frame.image();
        image[i][0] = image[i][0].saturating_add(10);
        let judged = judge(&r, &image, &none);
        assert_eq!(
            judged
                .failures
                .iter()
                .map(|f| (f.0, f.1))
                .collect::<Vec<_>>(),
            [(px, py)],
            "{}: lệch 10 mã ở pixel của B phải đỏ",
            mode.name()
        );
        assert!(!judged.excluded[i], "{}: pixel không bị loại", mode.name());
        assert!(
            !r.frame.pixel_uncertain(px, py),
            "{}: mặt nạ không chắc của A không ra ngoài scissor của A",
            mode.name()
        );
    }
}
