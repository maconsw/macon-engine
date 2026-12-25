//! Cạnh ra ngoài đích (b7 fix1, `changes/WP-PATH.md` 3.14 và mục 10): phép dò cắt theo khối cắt trên chính device mà
//! Oracle 1 dùng để chọn mô hình tham chiếu ([`clipping_on`]), ca tối giản một render (H2: GPU cắt tam giác, sinh đỉnh
//! mới) và H3 (đỉnh gửi lên GPU khác đỉnh tham chiếu, CPU). Phép quét khoảng cách của H1 chỉ còn trong mục 10 (số đo
//! và cách tái hiện), không còn mã.

use super::*;
use crate::gpu::msaa_probe_tests::scissor_probe;
use crate::graphics::path_ref::Clipping;

/// Ba mô hình so cùng ảnh GPU.
const MODELS: [Clipping; 3] = [Clipping::None, Clipping::Exact, Clipping::Float];

/// Cạnh đích của phép dò và thí nghiệm (px, scale 1).
const SIDE: f32 = 128.0;

/// Tham chiếu của một list toàn path (không lồng) với mô hình cắt `clipping`.
fn frame_of(
    list: &DisplayList,
    scale: f32,
    target: Target,
    mode: Mode,
    clipping: Clipping,
) -> Frame {
    let background = golden_cpu::composite([0.0; 4], BACKGROUND);
    let mut frame = Frame::new(target, mode, background);
    for p in list.iter() {
        let Primitive::Path(p) = p else {
            panic!("chỉ list toàn path")
        };
        let mesh = mesh_of(&p.path, p.style, scale);
        let raster = path_ref::path_raster_clipped(&mesh, p.offset, scale, target, clipping);
        frame.draw(
            &raster,
            &path_ref::path_source(p.color, p.paint.as_deref(), scale, p.offset),
        );
    }
    frame
}

/// Toạ độ `v` (px) dời về `(k + 1/4)/256`: cách nút snap và điểm giữa hai nút đúng 1/4 nút (đỉnh gốc luôn chắc).
fn quarter(v: f64) -> f64 {
    ((v * 256.0).floor() + 0.25) / 256.0
}

/// Tam giác ngẫu nhiên: hai đỉnh trong đích `SIDE`, đỉnh thứ ba cách mép trên `d` px; cạnh xiên.
fn leaving_triangle(rng: &mut Rng, d: f64) -> [[f64; 2]; 3] {
    let a = [
        quarter(rng.range(8.0, 120.0)),
        quarter(rng.range(24.0, 120.0)),
    ];
    let b = [
        quarter(rng.range(8.0, 120.0)),
        quarter(rng.range(24.0, 120.0)),
    ];
    let apex = [quarter(rng.range(8.0, 120.0)), quarter(-d)];
    [a, b, apex]
}

/// List một tam giác tô mực đục (toạ độ `k/1024` px nên `f32` chính xác).
fn triangle_list(t: [[f64; 2]; 3]) -> DisplayList {
    let p = |v: [f64; 2]| [v[0] as f32, v[1] as f32];
    let mut list = DisplayList::new();
    list.push_path(PathPrimitive::fill(
        polygon(&[p(t[0]), p(t[1]), p(t[2])]),
        FillRule::NonZero,
        golden_cpu::PATH_INK,
    ));
    list
}

/// Vẽ `list` trên đích `SIDE × SIDE` ở scale 1.
fn gpu_pixels(r: &mut OffscreenRenderer, list: &DisplayList) -> Vec<[u8; 4]> {
    pixels(
        &r.render(list, Size::new(SIDE, SIDE), 1.0, BACKGROUND, None)
            .expect("render"),
    )
}

/// Khoảng cách của đỉnh ngoài đích trong phép dò (px trên mép trên): gần như miền của bộ ngẫu nhiên (`offset`, nét rộng)
/// và xa (đỉnh miter dài). Xa hơn nữa thì cận [`path_ref::CLIP_SLACK`] của đỉnh mới (tỉ lệ với toạ độ đỉnh cha: ≈ 5 nút ở
/// 10.000 px) làm mọi mẫu mà hai mô hình khác nhau thành không chắc, phép dò không còn phân biệt được (đo, mục 10).
const PROBE_DISTANCES: [f64; 2] = [2.0, 1_000.0];
/// Số tam giác tối đa thử để tìm một tam giác mà hai mô hình khác nhau.
const PROBE_TRIES: usize = 4_000;
/// Hạt của phép dò.
const PROBE_SEED: u64 = 0x5eed_b007_c11b_0000;

/// Hạt của luồng tam giác ở khoảng cách `d` và chế độ thứ `m` (0 `Off`, 1 `X4`): mỗi (khoảng cách, chế độ) một luồng
/// riêng, nên hai chế độ dò trên hai tam giác độc lập (hai bằng chứng). `m` vào bit 32: bit 0 bị `Rng::new` đặt lại
/// (`seed | 1`), nên phép XOR ở bit 0 (bản trước b7 fix4) cho hai chế độ cùng một luồng (review pathb7-r3 mục 11); các
/// bit thấp 32 của `d.to_bits()` ở hai khoảng cách của [`PROBE_DISTANCES`] đều 0.
fn probe_seed(d: f64, m: usize) -> u64 {
    PROBE_SEED ^ d.to_bits() ^ ((m as u64) << 32)
}

/// Một ô (khoảng cách, chế độ) của phép dò cắt.
pub(super) struct ProbeCell {
    d: f64,
    mode: Mode,
    /// Tam giác phân biệt đầu tiên và tham chiếu `[Clipping::None, Clipping::Exact]` của nó; `None` nếu
    /// [`PROBE_TRIES`] tam giác đều không phân biệt được.
    found: Option<([[f64; 2]; 3], [Frame; 2])>,
}

/// Các ô của phép dò cắt, theo thứ tự [`PROBE_DISTANCES`] rồi chế độ (`Off`, `X4`). Chỉ CPU, tất định, không phụ thuộc
/// scale hay device, nên cả tiến trình tìm một lần: ở `d = 1000` phép tìm mất cả phút, và khi mỗi test tự tìm lại thì nó
/// chiếm hơn nửa hạn chạy của watchdog trên máy tải nặng. Test gọi hàm này TRƯỚC khi bật `test_watchdog`: hạn đó canh
/// GPU treo, còn phép tìm không chạm GPU và có trần [`PROBE_TRIES`].
pub(super) fn probe_cells() -> &'static [ProbeCell] {
    static CELLS: LazyLock<Vec<ProbeCell>> = LazyLock::new(|| {
        let target = Target::new(SIDE as u32, SIDE as u32);
        let mut cells = Vec::new();
        for d in PROBE_DISTANCES {
            for (m, mode) in [Mode::Aliased, Mode::Msaa4].into_iter().enumerate() {
                let mut rng = Rng::new(probe_seed(d, m));
                let found = (0..PROBE_TRIES).find_map(|_| {
                    let tri = leaving_triangle(&mut rng, d);
                    let list = triangle_list(tri);
                    let frames = [Clipping::None, Clipping::Exact]
                        .map(|c| frame_of(&list, 1.0, target, mode, c));
                    let (a, b) = (frames[0].image(), frames[1].image());
                    let differs = (0..target.pixels()).any(|i| {
                        let (x, y) = ((i as u32) % target.width, (i as u32) / target.width);
                        max_diff(a[i], b[i]) > path_ref::PIXEL_TOLERANCE
                            && !frames[0].pixel_uncertain(x, y)
                            && !frames[1].pixel_uncertain(x, y)
                    });
                    differs.then_some((tri, frames))
                });
                cells.push(ProbeCell { d, mode, found });
            }
        }
        cells
    });
    &CELLS
}

/// Tiền đề mới của 3.14 (b7 fix1), dò trên device của `renderers` (`[Off, X4, ..]`) trước mọi phép so: với mỗi khoảng
/// cách của [`PROBE_DISTANCES`] và mỗi chế độ, lấy ([`probe_cells`]: CPU, tất định) tam giác đầu tiên có một pixel được so mà
/// `Clipping::None` và `Clipping::Exact` cho ảnh khác nhau, vẽ nó, và chọn mô hình khớp ảnh GPU (0 pixel ngoài dung sai)
/// trong khi mô hình kia không khớp. Bốn phán quyết phải cùng một mô hình; không thì **đỏ** với lý do riêng (adapter cắt
/// theo cách khác, vd. guard band hữu hạn): không so G-1/G-2 với mô hình sai, không ngoại lệ theo adapter.
///
/// Trước khi khẳng định, in kết luận thành một dòng `MEASURED path-clip-probe adapter="…" clips=<true|false|unknown> …`
/// thẳng vào stderr của tiến trình bằng `scissor_probe::line` (không qua `eprintln!`): job Windows (WARP)
/// chạy `cargo test` không `--nocapture` nên giữ lại `eprintln!` của test qua, còn dòng ghi thẳng vẫn có trong log CI.
/// `unknown`: bốn phán quyết không cùng một mô hình (test đỏ ngay sau đó).
pub(super) fn clipping_on(renderers: &mut [OffscreenRenderer]) -> Clipping {
    let adapter = renderers[0].adapter_name().to_owned();
    let mut verdicts = Vec::new();
    let mut cells = Vec::new();
    for ProbeCell { d, mode, found } in probe_cells() {
        assert!(
            found.is_some(),
            "phép dò cắt: không tìm được tam giác phân biệt ở d={d} {}",
            mode.name()
        );
        let (tri, frames) = found.as_ref().expect("đã kiểm ở trên");
        let renderer = &mut renderers[usize::from(*mode == Mode::Msaa4)];
        let gpu = gpu_pixels(renderer, &triangle_list(*tri));
        let fails = frames.each_ref().map(|f| f.compare(&gpu).failures.len());
        let verdict = match fails {
            [0, f] if f > 0 => Some(Clipping::None),
            [f, 0] if f > 0 => Some(Clipping::Exact),
            _ => None,
        };
        eprintln!(
            "MEASURED path-random-clipping adapter=\"{adapter}\" d={d} mode={} triangle={tri:?} \
             failures(none,exact)={fails:?} verdict={verdict:?}",
            mode.name()
        );
        verdicts.push(verdict);
        cells.push(format!("d={d}/{}:{fails:?}", mode.name()));
    }
    let first = verdicts[0];
    let unique = first.is_some() && verdicts.iter().all(|v| *v == first);
    let clips = match first {
        Some(Clipping::None) if unique => "false",
        Some(Clipping::Exact) if unique => "true",
        _ => "unknown",
    };
    scissor_probe::line(&format!(
        "MEASURED path-clip-probe adapter=\"{adapter}\" clips={clips} verdicts={verdicts:?} \
         failures(none,exact)=[{}]",
        cells.join(" ")
    ));
    assert!(
        unique,
        "\"{adapter}\": phép dò cắt {verdicts:?} (d = {PROBE_DISTANCES:?}, Off/X4): adapter không khớp một mô hình cắt duy \
         nhất (không cắt, hay cắt theo khối cắt) ở mọi khoảng cách: tiền đề 3.14 không đạt, không so G-1/G-2"
    );
    first.expect("đã kiểm ở trên")
}

/// Ca tối giản (b7 fix1, mục 10): MỘT tam giác, hai đỉnh trong đích 128 × 128, đỉnh `C` cách mép trên 0,499 px; cạnh
/// `C–B` xiên. Rút từ quét khoảng cách (d = 0,5, tam giác 1), cùng lớp với 42 pixel của b7.
const MINIMAL: [[f64; 2]; 3] = [
    [22.4072265625, 97.6298828125],
    [98.7548828125, 117.9619140625],
    [33.5869140625, -0.4990234375],
];
/// Pixel mà hai mô hình khác nhau ở [`MINIMAL`] (`X4`).
const MINIMAL_PIXEL: (u32, u32) = (64, 56);

/// Chuỗi biến đổi của một đỉnh pixel `p`: NDC `f32` (bit), pixel `f64` của tham chiếu và nút snap, pixel `f32` kiểu viewport
/// (`ndc × s + s`, hai phép làm tròn) và kiểu FMA (một phép làm tròn) cùng nút snap.
fn vertex_chain(p: [f64; 2], target: Target) -> String {
    let ndc = path_ref::to_ndc(p, target);
    let back = path_ref::ndc_to_pixel(ndc, target);
    let (sx, sy) = (target.width as f32 * 0.5, target.height as f32 * 0.5);
    let two = [ndc[0] * sx + sx, ndc[1] * -sy + sy];
    let fma = [ndc[0].mul_add(sx, sx), ndc[1].mul_add(-sy, sy)];
    let node = |v: [f64; 2]| [path_ref::snap(v[0]), path_ref::snap(v[1])];
    format!(
        "pixel {p:?} → NDC f32 [{:e}, {:e}] (bit {:08x} {:08x}) → pixel f64 {back:?} nút {:?}; viewport f32 nút {:?}; \
         FMA f32 nút {:?}",
        ndc[0],
        ndc[1],
        ndc[0].to_bits(),
        ndc[1].to_bits(),
        node(back),
        node(two.map(f64::from)),
        node(fma.map(f64::from))
    )
}

/// Ca tối giản, một render `X4`: in giá trị GPU và tham chiếu của từng mô hình ở [`MINIMAL_PIXEL`], 4 vị trí mẫu, độ phủ
/// từng mẫu, khoảng cách mẫu tới cạnh biên gần nhất (nút) của từng mô hình, và chuỗi biến đổi đỉnh. Trước đó, trên cùng
/// device, tiền đề 1 (vị trí 4 mẫu) và phép dò [`clipping_on`] như Oracle 1 (review pathb7-r3 mục 8). Khẳng định: hai mô
/// hình khác nhau ở pixel đó (CPU, mọi adapter), và ảnh GPU khớp (0 pixel ngoài dung sai) đúng mô hình mà phép dò chọn:
/// "không cắt" (`None` khớp, `Exact` và `Float` lệch) hay "cắt" (`Exact` và `Float` cùng khớp, `None` lệch). Ca tối giản
/// là bằng chứng thứ hai, độc lập với tam giác của phép dò: hai kết luận khác nhau là đỏ.
#[test]
fn leaving_edge_minimal_case() {
    // Trước watchdog, như `run_scale`.
    probe_cells();
    let _watchdog = crate::gpu::test_watchdog();
    let mut renderers = Vec::new();
    for msaa in [Msaa::Off, Msaa::X4] {
        let Some(r) = renderer_at(msaa) else { return };
        renderers.push(r);
    }
    require_standard_positions(&renderers[1], Msaa::X4);
    let probed = clipping_on(&mut renderers);
    let r = &mut renderers[1];
    let list = triangle_list(MINIMAL);
    let gpu = gpu_pixels(r, &list);
    let target = Target::new(SIDE as u32, SIDE as u32);
    let mode = Mode::Msaa4;
    let (x, y) = MINIMAL_PIXEL;
    let i = (y * target.width + x) as usize;
    let mesh = mesh_of(
        &polygon(&MINIMAL.map(|v| v.map(|c| c as f32))),
        PathStyle::Fill(FillRule::NonZero),
        1.0,
    );
    let rasters =
        MODELS.map(|c| path_ref::path_raster_clipped(&mesh, pt(0.0, 0.0), 1.0, target, c));
    let frames = MODELS.map(|c| frame_of(&list, 1.0, target, mode, c));
    let images = frames.each_ref().map(Frame::image);
    eprintln!(
        "MEASURED leaving-minimal adapter=\"{}\" pixel ({x}, {y}) X4: GPU {:?}; tham chiếu none {:?} exact {:?} float {:?}",
        r.adapter_name(),
        gpu[i],
        images[0][i],
        images[1][i],
        images[2][i]
    );
    for (k, p) in mesh.positions.iter().enumerate() {
        eprintln!(
            "  đỉnh {k}: {}",
            vertex_chain([f64::from(p[0]), f64::from(p[1])], target)
        );
    }
    for (c, raster) in MODELS.iter().zip(&rasters) {
        eprintln!(
            "  {c:?}: đỉnh (nút; chỉ số ≥ {} là đỉnh mới của phép cắt) {:?}",
            mesh.positions.len(),
            raster.vertices()
        );
    }
    for (s, o) in mode.offsets().iter().enumerate() {
        let q = [
            i64::from(x) * path_ref::NODES + o[0],
            i64::from(y) * path_ref::NODES + o[1],
        ];
        let mut line = format!("  mẫu {s} tại {q:?} (nút):");
        for (c, raster) in MODELS.iter().zip(&rasters) {
            let mut cover = 0;
            raster.for_each_cover(mode, |_, px, py, k| {
                cover += u32::from((px, py, k) == (x, y, s));
            });
            let v = raster.vertices();
            let (d, e) = raster
                .edges()
                .iter()
                .filter(|e| e.kind != path_ref::EdgeKind::Interior)
                .map(|e| {
                    let (a, b) = (v[e.a as usize], v[e.b as usize]);
                    let d = segment_distance(
                        q.map(|c| c as f64),
                        a.map(|c| c as f64),
                        b.map(|c| c as f64),
                    );
                    (d, (a, b))
                })
                .fold((f64::INFINITY, ([0, 0], [0, 0])), |m, t| {
                    if t.0 < m.0 { t } else { m }
                });
            line += &format!(
                " {c:?} phủ {cover}, cạnh biên gần nhất {:?}→{:?} cách {d:.4} nút;",
                e.0, e.1
            );
        }
        eprintln!("{line}");
    }
    let fails = frames.each_ref().map(|f| f.compare(&gpu).failures.len());
    eprintln!("MEASURED leaving-minimal failures(none,exact,float)={fails:?}");
    assert!(
        max_diff(images[0][i], images[1][i]) > path_ref::PIXEL_TOLERANCE,
        "ca tối giản phải phân biệt hai mô hình ở ({x}, {y})"
    );
    let clipped = fails[1] == 0 && fails[2] == 0 && fails[0] > 0;
    let unclipped = fails[0] == 0 && fails[1] > 0 && fails[2] > 0;
    let agrees = match probed {
        Clipping::Exact => clipped,
        Clipping::None => unclipped,
        _ => false,
    };
    assert!(
        agrees,
        "\"{}\": phép dò chọn {probed:?} nhưng ảnh GPU của ca tối giản không khớp đúng mô hình đó: pixel ngoài dung sai \
         (none, exact, float) = {fails:?}",
        r.adapter_name()
    );
}

/// Hai chế độ của phép dò rút tam giác từ hai luồng khác nhau ở cùng khoảng cách (review pathb7-r3 mục 11): tam giác
/// đầu tiên của hai luồng khác nhau. Không GPU.
#[test]
fn probe_modes_draw_from_independent_streams() {
    for d in PROBE_DISTANCES {
        let first = |m: usize| leaving_triangle(&mut Rng::new(probe_seed(d, m)), d);
        assert_ne!(first(0), first(1), "d = {d}: hai chế độ cùng một luồng");
    }
}

/// H3 (CPU): đỉnh mà sản phẩm ghi vào buffer (`gpu::write_mesh`, cùng lưới, `offset_pixels` và đích như `gpu/draw.rs`)
/// trùng từng bit với NDC `f32` mà tham chiếu dùng (`path_ref::to_ndc`), trên mọi lớp hợp lệ của 2.000 ca.
#[test]
fn product_vertices_equal_reference_ndc() {
    let mut vertices_checked = 0_usize;
    for (s, &(scale, name)) in golden_cpu::SCALES.iter().enumerate() {
        let target = Target::new(
            (CANVAS.width * scale).ceil() as u32,
            (CANVAS.height * scale).ceil() as u32,
        );
        for index in 0..CASES_PER_SCALE {
            let case = generate(s, index);
            for layer in case.layers.iter().filter(|l| l.valid) {
                let mesh = mesh_for(layer, scale).expect("lưới");
                let offset = offset_pixels(layer.offset, scale);
                let (mut bytes, mut indices) = (Vec::new(), Vec::new());
                crate::gpu::write_mesh(
                    &mesh,
                    offset,
                    (target.width, target.height),
                    0,
                    0,
                    &mut bytes,
                    &mut indices,
                );
                for (k, q) in mesh.positions.iter().enumerate() {
                    let p = [f64::from(q[0]) + offset[0], f64::from(q[1]) + offset[1]];
                    let want = path_ref::to_ndc(p, target);
                    let word = |w: usize| {
                        let at = 12 * k + 4 * w;
                        u32::from_le_bytes(bytes[at..at + 4].try_into().expect("4 byte"))
                    };
                    assert_eq!(
                        [word(0), word(1)],
                        want.map(f32::to_bits),
                        "{name} ca {index} đỉnh {k}"
                    );
                    vertices_checked += 1;
                }
            }
        }
    }
    eprintln!("MEASURED leaving-h3 vertices_bit_equal={vertices_checked}");
    assert!(vertices_checked > 0);
}
