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
//! **Oracle 2 và 4** (CPU, cùng bộ sinh, `offset = 0`, mô-đun `winding_oracle`): số vòng quấn và khoảng cách tới đường
//! tâm làm phẳng ở `τ_o` theo đúng khoảng an toàn của 6.4; lưới tô bội ≤ 1; lưới nét: in phần trăm mẫu bội > 1.
//!
//! Tái hiện một ca: `MACON_PATH_RANDOM_CASE=<scale>:<ca>` (scale là chỉ số trong `golden_cpu::SCALES`) với test
//! [`random_selected_case`] chỉ vẽ ca đó, ở đúng ô và đích của nó; các test theo scale luôn chạy đủ mọi ca, có đặt biến
//! hay không. Test in lệnh đầy đủ khi đỏ.
//!
//! **Chia phần**: mỗi scale chạy thành [`PARTS`] test ([`part_renders`]). Tham chiếu CPU của cả scale mất tới khoảng
//! 100 s ở máy tải nhẹ; trong một test thì trên máy tải nặng nó vượt hạn chạy của `crate::gpu::test_watchdog` dù không gì treo.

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
mod winding_oracle;

use generator::*;
use reference::*;
use winding_oracle::*;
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
/// Số ca so ở `Msaa::Auto` mỗi scale.
const AUTO_CASES: usize = if AUTO_RENDERS * PER_RENDER < CASES_PER_SCALE {
    AUTO_RENDERS * PER_RENDER
} else {
    CASES_PER_SCALE
};
/// Số lần vẽ của mỗi scale (lô cuối có thể thiếu ca).
const RENDERS_PER_SCALE: usize = CASES_PER_SCALE.div_ceil(PER_RENDER);
/// Số phần của mỗi scale; mỗi phần là một test có renderer và watchdog riêng. Khớp số test `part_*` của [`scale_tests`].
const PARTS: usize = 4;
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
    /// Ca có ít nhất một pixel mực được so: pixel mà **tham chiếu CPU** phủ bằng một mẫu của ca trong scissor của ca
    /// ([`Reference::owners`]) và không bị loại. Đo độ phủ của tham chiếu được so, không đo mực trên ảnh GPU (ảnh GPU
    /// thiếu mực ở pixel đó thì phép so đã đỏ).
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

/// Số phần đã xong của một scale và số liệu gộp từng chế độ.
type ScaleTotal = (usize, [Tally; 3]);

/// Gộp các phần của từng scale: phần xong cuối kiểm độ phủ mực của cả scale, và
/// in dòng tổng khi đủ bốn scale (một lượt chạy cả bộ).
static TOTALS: LazyLock<Mutex<Vec<ScaleTotal>>> =
    LazyLock::new(|| Mutex::new(vec![Default::default(); golden_cpu::SCALES.len()]));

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

/// Vẽ `list` lên `CANVAS` ở `scale`, đồng hồ đứng yên (không thời gian thật); kèm công việc của lần vẽ.
fn draw_list(
    r: &mut OffscreenRenderer,
    list: &DisplayList,
    scale: f32,
) -> (Result<Image, Error>, crate::profile::FrameWork) {
    r.render_attempt(
        1,
        crate::profile::ProfileLevel::Counters,
        list,
        CANVAS,
        scale,
        BACKGROUND,
        None,
        &|| *START,
    )
}

/// Một lần vẽ của Oracle 1: scale thứ `scale_index`, chế độ, số thứ tự lần vẽ và các ca đã vẽ.
struct Drawing<'a> {
    scale_index: usize,
    msaa: Msaa,
    render: usize,
    drawn: &'a [usize],
}

/// Như [`draw_list`]; lỗi thành thông báo đủ để tái hiện (review pathb7-r3 mục 5): scale, chế độ, lần vẽ, các ca đã
/// vẽ và phần tái hiện của [`reproduce`] (lệnh từng ca và lệnh cả scale). Oracle 3 (3.15): lớp sai chỉ bị bỏ và đếm,
/// không thành lỗi khung, nên mọi `Err` là đỏ.
fn draw_checked(
    r: &mut OffscreenRenderer,
    list: &DisplayList,
    scale: f32,
    at: &Drawing,
) -> Result<(Image, crate::profile::FrameWork), String> {
    let (image, work) = draw_list(r, list, scale);
    image.map(|image| (image, work)).map_err(|e| {
        format!(
            "path-random {} {:?} render {}: render phải Ok (lớp sai không phải lỗi khung), nhận {e:?}; ca {:?}\n{}",
            golden_cpu::SCALES[at.scale_index].1,
            at.msaa,
            at.render,
            at.drawn,
            reproduce(at.scale_index, Some(&culprit_of(at.drawn)))
        )
    })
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

/// Mô-đun chứa [`PARTS`] test của scale thứ `scale_index` (`random_paths_match_the_reference_at_<tên scale>`).
fn scale_test(scale_index: usize) -> String {
    format!(
        "random_paths_match_the_reference_at_{}",
        golden_cpu::SCALES[scale_index].1
    )
}

/// Các lần vẽ của phần thứ `part` (từ 0): các đoạn liền nhau, phủ mỗi lần vẽ của scale đúng một lần.
fn part_renders(part: usize) -> std::ops::Range<usize> {
    part * RENDERS_PER_SCALE / PARTS..(part + 1) * RENDERS_PER_SCALE / PARTS
}

/// Số ca của các lần vẽ `renders` (lô cuối của scale có thể thiếu ca).
fn cases_in(renders: &std::ops::Range<usize>) -> usize {
    let first = |render: usize| (render * PER_RENDER).min(CASES_PER_SCALE);
    first(renders.end) - first(renders.start)
}

/// Số ca phải so ở từng chế độ của [`MODES`] trong các lần vẽ `renders` (`Auto`: chỉ [`AUTO_RENDERS`] lần vẽ đầu).
fn expected_cases(renders: &std::ops::Range<usize>) -> [usize; 3] {
    let auto = renders.start.min(AUTO_RENDERS)..renders.end.min(AUTO_RENDERS);
    let all = cases_in(renders);
    [all, all, cases_in(&auto)]
}

/// Lệnh tái hiện cả scale thứ `scale_index` (mọi lô, mọi phần, đúng như lần chạy theo scale): lọc theo mô-đun, không
/// `--exact`; dấu `::` cuối giữ bộ lọc ở đúng một scale.
fn repro_scale(scale_index: usize) -> String {
    format!(
        "MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- offscreen::path_tests::random::{}:: \
         --nocapture",
        scale_test(scale_index)
    )
}

/// Nơi cần tái hiện khi Oracle 1 đỏ: các ca ứng viên của lỗi đầu tiên.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Culprit {
    /// Đúng một ứng viên: ca duy nhất phủ (hay có ô chứa) pixel đỏ, hoặc ca duy nhất của lần vẽ có lỗi.
    Case(usize),
    /// Nhiều ứng viên, chưa biết ca nào: các ca cùng phủ pixel đỏ, hoặc mọi ca của một lần vẽ có lỗi chung (bộ đếm, số
    /// mẫu của pass, render `Err`).
    Cases(Vec<usize>),
}

/// Thủ phạm có ứng viên `candidates` (các ca đã vẽ, hay các ca phủ pixel; review pathb7-r2 mục 5 và pathb7-r3 mục 6:
/// không chỉ ca đầu).
fn culprit_of(candidates: &[usize]) -> Culprit {
    match candidates {
        [c] => Culprit::Case(*c),
        _ => Culprit::Cases(candidates.to_vec()),
    }
}

/// Ứng viên của một pixel đỏ: mọi ca mà tham chiếu phủ pixel (`hit`, review pathb7-r3 mục 6: không chỉ ca đầu); không ca
/// nào phủ thì ca có ô chứa pixel (`tile`), rồi mọi ca đã vẽ (`drawn`).
fn pixel_candidates(hit: &[usize], tile: Option<usize>, drawn: &[usize]) -> Vec<usize> {
    match (hit, tile) {
        ([], Some(c)) => vec![c],
        ([], None) => drawn.to_vec(),
        _ => hit.to_vec(),
    }
}

/// Phần "tái hiện" của thông báo đỏ ở scale thứ `scale_index`: mô tả và lệnh của ca gây lỗi, hoặc lệnh của từng ứng
/// viên; luôn kèm lệnh cả scale, vì có lỗi chỉ hiện khi vẽ cả lô (pixel đỏ 1x của render 31 ở b7, mục 10 WP-PATH).
fn reproduce(scale_index: usize, culprit: Option<&Culprit>) -> String {
    let one = match culprit {
        Some(Culprit::Case(c)) => format!(
            "ca đầu tiên: {}\ntái hiện ca: {}",
            generate(scale_index, *c).describe(),
            repro(scale_index, *c)
        ),
        Some(Culprit::Cases(cases)) => format!(
            "lỗi đầu tiên có các ca ứng viên {cases:?} (cùng phủ pixel, hay cùng một lần vẽ), chưa xác định ca: tái hiện \
             từng ca:\n{}",
            cases
                .iter()
                .map(|&c| repro(scale_index, c))
                .collect::<Vec<_>>()
                .join("\n")
        ),
        None => "không xác định được ca gây lỗi".to_owned(),
    };
    format!(
        "{one}\ntái hiện cả scale (lỗi chỉ hiện khi vẽ cả lô không tái hiện được bằng một ca): {}",
        repro_scale(scale_index)
    )
}

/// `(pixel mực, pixel mực được so)` của từng ô: pixel mà tham chiếu phủ bằng một mẫu của ca ô đó trong scissor của ca
/// (`owners`), và trong số đó pixel không bị loại (`excluded`).
fn case_ink(owners: &[u8], excluded: &[bool]) -> [(usize, usize); PER_RENDER] {
    let mut ink = [(0, 0); PER_RENDER];
    for (&o, &skip) in owners.iter().zip(excluded) {
        for (slot, (px, compared)) in ink.iter_mut().enumerate() {
            if o & (1 << slot) != 0 {
                *px += 1;
                *compared += usize::from(!skip);
            }
        }
    }
    ink
}

/// Kết luận về mực của một ca khi chạy riêng (review pathb7-r3 mục 1): `inked` (có pixel mực được so), `no-ink` (tham
/// chiếu không phủ mẫu nào của ca trong scissor: ca rỗng hợp lệ, vd. hình nhỏ hơn mẫu hay scissor rỗng; chỉ nền được so)
/// hay `ink-all-excluded` (có mực nhưng mọi pixel mực bị loại: lần chạy này không kiểm được mực của ca).
fn ink_status((pixels, compared): (usize, usize)) -> &'static str {
    match (pixels, compared) {
        (0, _) => "no-ink",
        (_, 0) => "ink-all-excluded",
        _ => "inked",
    }
}

/// Phần của một scale mà [`run_scale`] vẽ.
#[derive(Clone, Copy)]
enum Scope {
    /// Mọi ca của phần này ([`part_renders`]).
    Part(usize),
    /// Chỉ ca này ([`random_selected_case`]).
    Case(usize),
}

/// Oracle 1 và bộ đếm trong khung (Oracle 3) của `scope` ở scale thứ `scale_index` (mỗi phần một test để thư viện chạy
/// song song phần CPU; khoá GPU tuần tự hoá phần vẽ).
fn run_scale(scale_index: usize, scope: Scope) {
    // Trước watchdog: phép tìm chỉ dùng CPU, tính một lần cho cả tiến trình.
    leaving::probe_cells();
    let _watchdog = crate::gpu::test_watchdog();
    let (test, label, renders, selected) = match scope {
        Scope::Part(part) => (
            format!("{}::part_{}", scale_test(scale_index), part + 1),
            format!(" part={}/{PARTS}", part + 1),
            part_renders(part),
            None,
        ),
        Scope::Case(case) => (
            SELECTED_TEST.to_owned(),
            String::new(),
            0..RENDERS_PER_SCALE,
            Some(case),
        ),
    };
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
        "path-random {name}{label}: seed 0x{SEED:x}, render {renders:?}, {PER_RENDER} ca mỗi render, adapter \"{}\", lọt \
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
    let batches = indices.chunks(PER_RENDER).enumerate();
    for (render, chunk) in batches.filter(|(render, _)| renders.contains(render)) {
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
            let at = Drawing {
                scale_index,
                msaa: MODES[m],
                render,
                drawn: &drawn,
            };
            let image = draw_checked(r, &list, scale, &at);
            assert!(
                image.is_ok(),
                "{}",
                image.as_ref().err().map_or("", String::as_str)
            );
            let (image, work) = image.expect("đã kiểm ở trên");
            let after = counters(r);
            let delta: Vec<u64> = after.iter().zip(before).map(|(a, b)| a - b).collect();
            if delta != [dropped, 0, 0, 0, 0] {
                problems.push(format!(
                    "{name} {:?} render {render}: bộ đếm (dropped, over_budget, effects_skipped, degraded, \
                     deferred) {delta:?}, mong đợi [{dropped}, 0, 0, 0, 0]; ca {drawn:?}",
                    MODES[m]
                ));
                first_bad.get_or_insert_with(|| culprit_of(&drawn));
            }
            // `Auto` chỉ xin 4 mẫu cho lớp có lượt path (3.10, `requested_samples`); list chỉ có path nên lần vẽ không
            // có lô nào (mọi path bị cull hay bỏ: ca rỗng chạy riêng, vd. `0:3`) là pass 1 mẫu.
            let samples = match MODES[m] {
                Msaa::Off => 1,
                Msaa::Auto if work.batches == 0 => 1,
                _ => MSAA_SAMPLES,
            };
            if r.gpu.drawn_samples != [samples] {
                problems.push(format!(
                    "{name} {:?} render {render}: số mẫu của pass {:?}, mong đợi [{samples}]; ca {drawn:?}",
                    MODES[m], r.gpu.drawn_samples
                ));
                first_bad.get_or_insert_with(|| culprit_of(&drawn));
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
            // Ảnh không có pixel nào được so là đỏ, kể cả khi chạy một ca (review pathb7-r3 mục 1): mọi pixel bị loại
            // thì "0 pixel ngoài dung sai" không nói gì.
            assert!(
                judged.comparison.compared > 0,
                "path-random {name} {:?} render {render}: không pixel nào được so ({} bị loại); ca {drawn:?}\n{}",
                MODES[m],
                judged.comparison.excluded,
                reproduce(scale_index, Some(&culprit_of(&drawn)))
            );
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
            let ink = case_ink(&refr.owners, &judged.excluded);
            for case in &cases {
                let (px, compared) = ink[case.slot()];
                t.inked += usize::from(compared > 0);
                if selected.is_some() {
                    // Chạy một ca: nói rõ mực của ca có được so không (ca rỗng hợp lệ khác ca bị loại hết).
                    eprintln!(
                        "MEASURED path-random-selected-ink scale={name} case={} mode={:?} ink_px={px} \
                         ink_compared_px={compared} status={}",
                        case.index,
                        MODES[m],
                        ink_status((px, compared))
                    );
                }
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
                let tile = tile_case(&drawn, x, y, scale);
                first_bad.get_or_insert_with(|| culprit_of(&pixel_candidates(&hit, tile, &drawn)));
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
        eprintln!(
            "{}",
            t.line(&format!("scale={name}{label} mode={:?}", MODES[m]))
        );
    }
    eprintln!(
        "MEASURED path-random-time scale={name}{label} seconds={:.1} (gồm chờ khoá GPU) gpu={:.1} reference={:.1} judge={:.1}",
        started.elapsed().as_secs_f64(),
        seconds[0],
        seconds[1],
        seconds[2]
    );
    // Số liệu của cả scale, chỉ ở phần xong cuối cùng.
    let mut whole_scale = None;
    if selected.is_none() {
        let mut totals = TOTALS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (done, sums) = &mut totals[scale_index];
        *done += 1;
        for (sum, t) in sums.iter_mut().zip(&tally) {
            sum.add(t);
        }
        if *done == PARTS {
            whole_scale = Some(sums.clone());
        }
        if totals.iter().all(|(done, _)| *done == PARTS) {
            for (m, mode) in MODES.iter().enumerate() {
                let mut all = Tally::default();
                for (_, sums) in totals.iter() {
                    all.add(&sums[m]);
                }
                eprintln!("{}", all.line(&format!("scale=all mode={mode:?}")));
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
        // Số ca đúng từng chế độ (review pathb7-r3 mục 2: bớt lần vẽ `Auto` phải đỏ), rồi độ phủ mực riêng từng chế độ,
        // cả `Auto`, trên mọi ca của scale (tỉ lệ của riêng một phần dao động quanh ngưỡng).
        assert_eq!(
            [tally[0].cases, tally[1].cases, tally[2].cases],
            expected_cases(&renders),
            "{name}{label}: số ca đã so (Off, X4, Auto)"
        );
        for (m, t) in whole_scale.iter().flatten().enumerate() {
            assert!(
                t.inked * 100 >= t.cases * MIN_INKED_PERCENT,
                "{name} {:?}: chỉ {}/{} ca có pixel mực được so (seed 0x{SEED:x})",
                MODES[m],
                t.inked,
                t.cases
            );
        }
    }
}

/// Oracle 1 của mọi ca thuộc phần `part` ở scale thứ `scale_index` (test theo scale): [`ONLY_ENV`] không áp dụng ở đây
/// (review pathb7-r2 mục 4: test của scale khác từng xanh mà không vẽ ca nào khi biến chọn ca của scale khác); có đặt thì
/// chỉ nhắc test chạy ca được chọn. Mô-đun của test là [`scale_test`] của scale: lệnh tái hiện cả scale ([`repro_scale`])
/// gọi đủ các phần.
fn run_part(scale_index: usize, part: usize) {
    if std::env::var_os(ONLY_ENV).is_some() {
        eprintln!(
            "path-random {}: {ONLY_ENV} chỉ áp dụng cho {SELECTED_TEST}; test này vẫn vẽ đủ {} ca",
            golden_cpu::SCALES[scale_index].1,
            cases_in(&part_renders(part))
        );
    }
    run_scale(scale_index, Scope::Part(part));
}

/// [`PARTS`] test của một scale trong một mô-đun mang tên scale ([`scale_test`]).
macro_rules! scale_tests {
    ($(#[$doc:meta])* $scale:ident, $index:expr) => {
        $(#[$doc])*
        mod $scale {
            const _: () = assert!(super::PARTS == 4, "mỗi phần một test dưới đây");

            #[test]
            fn part_1() {
                super::run_part($index, 0);
            }

            #[test]
            fn part_2() {
                super::run_part($index, 1);
            }

            #[test]
            fn part_3() {
                super::run_part($index, 2);
            }

            #[test]
            fn part_4() {
                super::run_part($index, 3);
            }
        }
    };
}

scale_tests!(
    /// Oracle 1 (6.4): 500 ca ở 1x, vẽ ở `Off` và `X4` (tập con ở `Auto`), ảnh GPU = tham chiếu cùng lưới theo
    /// G-1/G-2/G-4; bộ đếm của mỗi lần vẽ đúng lớp ca (3.15).
    random_paths_match_the_reference_at_1x,
    0
);
scale_tests!(
    /// Như [`random_paths_match_the_reference_at_1x`](super::random_paths_match_the_reference_at_1x), ở 1,25x.
    random_paths_match_the_reference_at_1_25x,
    1
);
scale_tests!(
    /// Như [`random_paths_match_the_reference_at_1x`](super::random_paths_match_the_reference_at_1x), ở 1,5x.
    random_paths_match_the_reference_at_1_5x,
    2
);
scale_tests!(
    /// Như [`random_paths_match_the_reference_at_1x`](super::random_paths_match_the_reference_at_1x), ở 2x.
    random_paths_match_the_reference_at_2x,
    3
);

/// Chia phần không bớt ca nào: các phần nối nhau phủ mỗi lần vẽ đúng một lần, và số ca phải so cộng lại bằng số ca của cả
/// scale ở từng chế độ. Không GPU.
#[test]
fn parts_cover_every_case_of_a_scale_once() {
    let renders: Vec<usize> = (0..PARTS).flat_map(part_renders).collect();
    assert_eq!(renders, (0..RENDERS_PER_SCALE).collect::<Vec<_>>());
    let mut sum = [0; 3];
    for part in 0..PARTS {
        for (s, n) in sum.iter_mut().zip(expected_cases(&part_renders(part))) {
            *s += n;
        }
    }
    assert_eq!(sum, [CASES_PER_SCALE, CASES_PER_SCALE, AUTO_CASES]);
}

/// Tái hiện một ca của Oracle 1: vẽ đúng ca do [`ONLY_ENV`] chọn (`<chỉ số scale>:<chỉ số ca>`), ở ô và đích của nó, và
/// khẳng định đã so đúng một ca ở mỗi chế độ. Không đặt biến thì không có gì để tái hiện: test không vẽ gì (các test theo
/// scale chạy mọi ca).
#[test]
fn random_selected_case() {
    let Some((scale_index, case)) = only_case() else {
        eprintln!("path-random: {ONLY_ENV} không đặt, không có ca nào để tái hiện");
        return;
    };
    run_scale(scale_index, Scope::Case(case));
}

// -------------------------------------------------------------- hàm thuần của bộ ngẫu nhiên

/// Nhãn kiểu, nguồn màu và lượng tử của một lớp hợp lệ ở `scale`, tính từ lớp cuối cùng của ca (sau mọi biến đổi của bộ
/// sinh, vd. cụm lớp mờ ghi đè màu và bỏ gradient, bước đặt giữa hai nút snap dời điểm): không tin nhãn ghi lúc sinh.
/// "lattice": mọi toạ độ là bội của 0,5 dp ([`on_lattice`]); "half-snap": mọi toạ độ ở điểm giữa hai nút
/// ([`on_half_nodes`]).
fn layer_features(layer: &Layer, scale: f32) -> Vec<&'static str> {
    let mut out = shape_tags(layer.kind, &layer.segs);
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

/// Nhãn hình của một lớp loại `kind` theo đoạn cuối `segs` (review pathb7-r3 mục 3, 4): sao/cụm là "star" khi đường
/// đi thật sự tự cắt ([`crosses_itself`]), không thì "star-repeated" (`{n/k}` với `gcd(n, k) > 1` đi lặp một đa giác
/// nhỏ hơn); lỗ là "holes" khi mỗi vòng nằm hẳn trong vòng trước ([`rings_nested`]), thêm "holes-both-directions" khi có
/// vòng quay mỗi chiều (dấu diện tích), không thì "holes-crossing" (vòng cắt hay chạm vòng ngoài: không phải lỗ lồng).
fn shape_tags(kind: Kind, segs: &[Seg]) -> Vec<&'static str> {
    match kind {
        Kind::Star | Kind::Cluster if crosses_itself(segs) => vec!["star"],
        Kind::Star | Kind::Cluster => vec!["star-repeated"],
        Kind::Holes => {
            let rings = flatten(segs, 1.0, ORACLE_TOLERANCE / 10.0);
            if !rings_nested(&rings) {
                return vec!["holes-crossing"];
            }
            let area = |r: &Sub| {
                r.segments(true)
                    .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
                    .sum::<f64>()
            };
            let (cw, ccw) = (
                rings.iter().any(|r| area(r) < 0.0),
                rings.iter().any(|r| area(r) > 0.0),
            );
            if cw && ccw {
                vec!["holes", "holes-both-directions"]
            } else {
                vec!["holes"]
            }
        }
        _ => Vec::new(),
    }
}

/// Dấu của tích có hướng `(b − a) × (c − a)`.
fn orient(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Hai đoạn cắt nhau thật (mỗi đoạn có hai đầu mút ở hai phía nghiêm của đường kia).
fn segments_cross(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    orient(a, b, c) * orient(a, b, d) < 0.0 && orient(c, d, a) * orient(c, d, b) < 0.0
}

/// Có hai cạnh không kề nhau của cùng một đường con (đóng ngầm) cắt nhau thật: chung đầu mút hay trùng nhau (đi lặp)
/// không tính.
fn crosses_itself(segs: &[Seg]) -> bool {
    flatten(segs, 1.0, ORACLE_TOLERANCE / 10.0)
        .iter()
        .any(|sub| {
            let edges: Vec<([f64; 2], [f64; 2])> = sub.segments(true).collect();
            let n = edges.len();
            (0..n).any(|i| {
                (i + 2..n)
                    .filter(|&j| !(i == 0 && j == n - 1))
                    .any(|j| segments_cross(edges[i].0, edges[i].1, edges[j].0, edges[j].1))
            })
        })
}

/// Mỗi vòng (đường con đóng ngầm) nằm hẳn trong vòng trước: mọi điểm của nó có số vòng quấn khác 0 đối với vòng trước
/// và cách vòng trước hơn `ORACLE_TOLERANCE`, và không cạnh nào của hai vòng cắt nhau. Ít hơn hai vòng là `false`.
fn rings_nested(rings: &[Sub]) -> bool {
    rings.len() >= 2
        && rings.windows(2).all(|pair| {
            let outer = &pair[..1];
            pair[1]
                .points
                .iter()
                .all(|&p| winding(outer, p) != 0 && distance_to(outer, p, true) > ORACLE_TOLERANCE)
                && !pair[1].segments(true).any(|(a, b)| {
                    pair[0]
                        .segments(true)
                        .any(|(c, d)| segments_cross(a, b, c, d))
                })
        })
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
    // Tất định, và mỗi ca một hạt: so dữ liệu của ca, không có chỉ số (review pathb7-r3 mục 10: `describe` luôn khác
    // nhờ chỉ số). 317 và 333 cùng ô và không ca nào là cụm (chỉ số `% CLUSTER_EVERY == 25`), nên ngoài hạt không gì
    // phân biệt chúng: đối chứng là ca 333 dựng bằng hạt của 317 cho đúng ca 317.
    let (i, j) = (317, 333);
    assert_eq!(generate(2, i).slot(), generate(2, j).slot(), "cùng ô");
    assert!(
        i % CLUSTER_EVERY != 25 && j % CLUSTER_EVERY != 25,
        "không ca nào là cụm"
    );
    let with_seed = |seed: u64, index: usize| {
        let mut rng = Rng::new(seed);
        (0..64)
            .find_map(|_| try_case(&mut rng, 2, index))
            .map(|c| c.content())
    };
    let a = generate(2, i).content();
    assert_eq!(a, generate(2, i).content(), "cùng hạt, cùng ca");
    assert_eq!(
        with_seed(case_seed(2, i), j),
        Some(a.clone()),
        "đối chứng: cùng hạt thì ca {j} trùng ca {i}"
    );
    assert_ne!(a, generate(2, j).content(), "hai ca cùng ô, khác hạt");
}

/// Đoạn của một vòng đóng qua `points` (dp).
fn ring_segs(points: &[[f64; 2]]) -> Vec<Seg> {
    let p = |v: [f64; 2]| [v[0] as f32, v[1] as f32];
    let mut segs = vec![Seg::Move(p(points[0]))];
    segs.extend(points[1..].iter().map(|&v| Seg::Line(p(v))));
    segs.push(Seg::Close);
    segs
}

/// Đỉnh của đa giác đều `sides` cạnh, bán kính `r`, tâm (16, 16), góc đầu `a0`, chiều `dir` (±1).
fn regular(sides: usize, r: f64, a0: f64, dir: f64) -> Vec<[f64; 2]> {
    (0..sides)
        .map(|i| {
            let a = a0 + dir * TAU * i as f64 / sides as f64;
            [16.0 + r * a.cos(), 16.0 + r * a.sin()]
        })
        .collect()
}

/// Nhãn hình đếm theo hình học của lớp cuối (review pathb7-r3 mục 3, 4). Đối chứng: sao `{6/2}` đi lặp tam giác hai lần,
/// không tự cắt, là "star-repeated"; `{5/2}` là "star". Lỗ: tam giác bán kính 13 với lục giác bán kính 9,1 thò ra ngoài
/// (bán kính nội tiếp của tam giác 6,5) là "holes-crossing"; lục giác 13 chứa tam giác 9,1 là "holes", thêm
/// "holes-both-directions" khi vòng trong quay ngược. Trên 2.000 ca: mọi lớp sao không tự cắt có đỉnh lặp (đường đi lặp,
/// không phải lỗi phép kiểm), và in số lớp mỗi nhãn. Không GPU.
#[test]
fn shape_tags_follow_the_geometry() {
    assert_eq!(star_order(6, 2), [0, 2, 4, 0, 2, 4]);
    assert_eq!(star_order(5, 2), [0, 2, 4, 1, 3]);
    let star = |n: usize, k: usize| {
        let points: Vec<[f64; 2]> = star_order(n, k)
            .into_iter()
            .map(|v| regular(n, 10.0, 0.3, 1.0)[v])
            .collect();
        ring_segs(&points)
    };
    assert_eq!(shape_tags(Kind::Star, &star(6, 2)), ["star-repeated"]);
    assert_eq!(shape_tags(Kind::Cluster, &star(6, 2)), ["star-repeated"]);
    assert_eq!(shape_tags(Kind::Star, &star(5, 2)), ["star"]);
    assert_eq!(shape_tags(Kind::Star, &star(7, 3)), ["star"]);
    let holes = |rings: &[Vec<[f64; 2]>]| {
        let segs: Vec<Seg> = rings.iter().flat_map(|r| ring_segs(r)).collect();
        shape_tags(Kind::Holes, &segs)
    };
    assert_eq!(
        holes(&[regular(3, 13.0, 0.0, 1.0), regular(6, 9.1, 0.0, 1.0)]),
        ["holes-crossing"]
    );
    assert_eq!(
        holes(&[regular(6, 13.0, 0.0, 1.0), regular(3, 9.1, 0.0, 1.0)]),
        ["holes"]
    );
    assert_eq!(
        holes(&[regular(6, 13.0, 0.0, 1.0), regular(3, 9.1, 0.0, -1.0)]),
        ["holes", "holes-both-directions"]
    );
    // Vòng thứ ba cắt vòng thứ hai: cả nhóm không phải lỗ lồng.
    assert_eq!(
        holes(&[
            regular(6, 13.0, 0.0, 1.0),
            regular(3, 9.1, 0.0, -1.0),
            regular(6, 5.2, 0.0, 1.0)
        ]),
        ["holes-crossing"]
    );
    let mut counts = BTreeMap::<&str, usize>::new();
    for scale_index in 0..golden_cpu::SCALES.len() {
        for index in 0..CASES_PER_SCALE {
            let case = generate(scale_index, index);
            for layer in case.layers.iter().filter(|l| l.valid) {
                let tags = shape_tags(layer.kind, &layer.segs);
                for t in &tags {
                    *counts.entry(t).or_default() += 1;
                }
                if tags == ["star-repeated"] {
                    let points = seg_points(&layer.segs);
                    assert!(
                        points
                            .iter()
                            .enumerate()
                            .any(|(i, p)| points[..i].contains(p)),
                        "sao không tự cắt mà không có đỉnh lặp: {}",
                        case.describe()
                    );
                }
            }
        }
    }
    eprintln!("MEASURED path-random-shape-tags {counts:?}");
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
/// phần tái hiện liệt kê lệnh của từng ca trong lô. Pixel nhiều ca cùng phủ giữ mọi ca làm ứng viên (review pathb7-r3
/// mục 6). Lệnh từng ca gọi [`random_selected_case`]; mọi phần tái hiện, kể cả khi không biết ca, kèm lệnh cả scale (mọi
/// phần), vì lỗi chỉ hiện khi vẽ cả lô không tái hiện được bằng một ca. Không GPU.
#[test]
fn render_failures_name_the_drawn_cases() {
    let chunk: Vec<usize> = (64..72).collect();
    let one = drawn_cases(&chunk, Some(66));
    assert_eq!(one, [66]);
    assert!(drawn_cases(&chunk, Some(3)).is_empty(), "ca ngoài lô");
    assert_eq!(drawn_cases(&chunk, None), chunk);
    assert_eq!(culprit_of(&one), Culprit::Case(66));
    let scale_command =
        "offscreen::path_tests::random::random_paths_match_the_reference_at_1_25x:: --nocapture";
    let text = reproduce(1, Some(&culprit_of(&one)));
    assert!(text.contains(&format!("{ONLY_ENV}=1:66 ")), "{text}");
    assert!(
        text.contains(&format!("random::{SELECTED_TEST} --exact")),
        "{text}"
    );
    assert!(text.contains(scale_command), "{text}");
    let batch = culprit_of(&chunk);
    assert_eq!(batch, Culprit::Cases(chunk.clone()));
    // Hai ca cùng phủ một pixel đỏ: cả hai là ứng viên, không chỉ ca đầu; không ca nào phủ: ca của ô, rồi cả lô.
    assert_eq!(pixel_candidates(&[65, 69], Some(65), &chunk), [65, 69]);
    assert_eq!(pixel_candidates(&[69], Some(65), &chunk), [69]);
    assert_eq!(pixel_candidates(&[], Some(65), &chunk), [65]);
    assert_eq!(pixel_candidates(&[], None, &chunk), chunk);
    assert_eq!(culprit_of(&[65, 69]), Culprit::Cases(vec![65, 69]));
    for (culprit, cases) in [(batch, &chunk[..]), (culprit_of(&[65, 69]), &[65, 69][..])] {
        let text = reproduce(1, Some(&culprit));
        for c in cases {
            assert!(
                text.contains(&format!("{ONLY_ENV}=1:{c} ")),
                "ca {c}: {text}"
            );
        }
        assert!(text.contains(scale_command), "{text}");
    }
    let unknown = reproduce(1, None);
    assert!(!unknown.contains(ONLY_ENV), "{unknown}");
    assert!(unknown.contains(scale_command), "{unknown}");
    // Tên trong lệnh cả scale là tên thật của bốn mô-đun theo scale.
    assert_eq!(scale_test(0), "random_paths_match_the_reference_at_1x");
    assert_eq!(scale_test(3), "random_paths_match_the_reference_at_2x");
}

/// Nhánh render `Err` của Oracle 1 (review pathb7-r3 mục 5): lỗi thật của `render_attempt` (scale 0 ⇒ đích cỡ 0,
/// `Error::InvalidSize`) thành thông báo có scale, chế độ, số lần vẽ, các ca đã vẽ, lệnh tái hiện từng ca và lệnh cả
/// scale. Đối chứng: cùng list ở scale của ca thì `Ok`.
#[test]
fn render_errors_carry_the_drawing_context() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer_at(Msaa::Off) else {
        return;
    };
    let drawn: Vec<usize> = (64..72).collect();
    let cases: Vec<Case> = drawn.iter().map(|&i| generate(1, i)).collect();
    let list = batch_list(&cases);
    let at = Drawing {
        scale_index: 1,
        msaa: Msaa::Off,
        render: 8,
        drawn: &drawn,
    };
    let control = draw_checked(&mut r, &list, golden_cpu::SCALES[1].0, &at);
    assert!(control.is_ok(), "đối chứng: {:?}", control.as_ref().err());
    // `Err` thành chuỗi rỗng: các phép `contains` dưới đây đỏ ở `assert!`.
    let text = draw_checked(&mut r, &list, 0.0, &at)
        .err()
        .unwrap_or_default();
    assert!(text.contains("InvalidSize"), "{text}");
    assert!(text.contains("path-random 1_25x Off render 8:"), "{text}");
    assert!(text.contains(&format!("ca {drawn:?}")), "{text}");
    for c in &drawn {
        assert!(
            text.contains(&format!("{ONLY_ENV}=1:{c} ")),
            "ca {c}: {text}"
        );
    }
    assert!(text.contains(&repro_scale(1)), "{text}");
}

/// Mực của từng ca (review pathb7-r3 mục 1): pixel mực của một ô là pixel tham chiếu phủ bằng mẫu của ca ô đó; pixel mực
/// được so là pixel mực không bị loại. Khi chạy một ca, ca không có mực (rỗng hợp lệ) khác ca có mực mà mọi pixel mực bị
/// loại. Không GPU.
#[test]
fn case_ink_tells_an_empty_case_from_a_masked_one() {
    // Ô 0 phủ hai pixel (một bị loại), ô 5 chung pixel bị loại với ô 0, ô 2 phủ một pixel bị loại, ô 1 không phủ gì.
    let owners = [0b0000_0001, 0b0010_0001, 0b0000_0100, 0];
    let excluded = [false, true, true, false];
    let ink = case_ink(&owners, &excluded);
    assert_eq!(
        [ink[0], ink[1], ink[2], ink[5]],
        [(2, 1), (0, 0), (1, 0), (1, 0)]
    );
    assert_eq!(ink_status(ink[0]), "inked");
    assert_eq!(ink_status(ink[1]), "no-ink");
    assert_eq!(ink_status(ink[2]), "ink-all-excluded");
    assert_eq!(ink_status(ink[5]), "ink-all-excluded");
}

/// Số mẫu không chắc và gần cạnh biên của một ca đếm mỗi mẫu một lần dù nhiều lớp của ca cùng đánh dấu nó (review
/// pathb7-r3 mục 7), như mặt nạ của `Frame` (hợp bằng OR): hai lớp cùng ô có chung cạnh dọc không chắc nên mẫu không chắc
/// và vùng gần cạnh chồng nhau; số của ca bằng số của hợp mặt nạ (`Frame::uncertain_counts`, chỉ có một ca) và nhỏ hơn
/// tổng số của từng lớp. Không GPU.
#[test]
fn case_uncertainty_counts_overlapping_layers_once() {
    let target = Target::new(16, 16);
    for mode in Mode::ALL {
        // Cạnh dọc ở điểm giữa hai nút snap (đỉnh không chắc), cách một mẫu của cột 4 nửa nút.
        let x = match mode {
            Mode::Aliased => 4.5,
            Mode::Msaa4 => 4.375,
        } + 1.0 / 512.0;
        let layer = |far: f64| Placed {
            slot: 3,
            raster: Raster::from_pixels(&[[x, -2.0], [x, 18.0], [far, 18.0]], &[0, 1, 2], target),
            color: Color::new(0.2, 0.4, 0.8, 0.5),
            paint: None,
            offset: pt(0.0, 0.0),
            copies: 1,
            scissor: Some([0, 0, 16, 16]),
        };
        let single =
            [12.0, 14.0].map(|far| reference(&[layer(far)], 1.0, target, mode).uncertain[3]);
        let both = reference(&[layer(12.0), layer(14.0)], 1.0, target, mode);
        let union = both.frame.uncertain_counts();
        let name = mode.name();
        assert!(
            union.0 > 0 && union.1 > 0,
            "{name}: có mẫu không chắc và gần cạnh {union:?}"
        );
        assert!(
            single[0].0 + single[1].0 > union.0 && single[0].1 + single[1].1 > union.1,
            "{name}: hai lớp phải chồng nhau: từng lớp {single:?}, hợp {union:?}"
        );
        assert_eq!(
            both.uncertain[3], union,
            "{name}: mỗi mẫu của ca đếm một lần"
        );
        assert_eq!(both.uncertain[0], (0, 0), "{name}: ô không có lớp");
    }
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
