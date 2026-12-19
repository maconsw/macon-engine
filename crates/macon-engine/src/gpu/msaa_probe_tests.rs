//! WP-MSAA b0 (chỉ test; `changes/WP-MSAA.md` 3.9, mục 5): dò khả năng 4 mẫu của adapter bằng wgpu thuần, không gọi
//! và không đổi mã sản phẩm. Mỗi phép dò chạy trên từng adapter mà bộ vẽ offscreen có thể chọn (cùng yêu cầu như
//! `OffscreenRenderer::new`: `force_fallback_adapter` bật và tắt, bỏ trùng theo tên và backend) và in một dòng ổn định
//! `MEASURED msaa-<phép dò> adapter="..." backend=...`, ghi thẳng vào stderr nên đọc được trong log CI cả khi không có
//! `--nocapture` (lavapipe ở job `gpu-linux`, WARP ở job `check` Windows):
//!
//! 1. `msaa-format`: cờ khả năng của các định dạng; `Rgba8UnormSrgb` (đích offscreen, `offscreen.rs` `FORMAT`) và
//!    `Bgra8UnormSrgb` (định dạng sRGB thường gặp của surface) phải có `MULTISAMPLE_X4` và `MULTISAMPLE_RESOLVE`
//!    (WebGPU Core bảo đảm, 3.1); định dạng khác chỉ in.
//! 2. `msaa-positions`: vị trí từng mẫu (đơn vị 1/16 pixel), so với bảng chuẩn (6, 2), (14, 6), (2, 10), (10, 14)
//!    (`graphics::golden_cpu::STANDARD_POSITIONS`). Lệch bảng chuẩn là phát hiện, chỉ in; mẫu không định vị được (ngoài
//!    pixel, không đơn điệu) là phép dò hỏng.
//! 3. `msaa-resolve`: phủ 1/4..4/4 mẫu màu trắng trên nền đen; sRGB phải ra mức của tham chiếu CPU
//!    (`golden_cpu::resolve_levels`, trung bình tuyến tính: 137/188/225/255) ± 1, `Unorm` 64/128/191/255 ± 1.
//! 4. `msaa-scissor`: phép dò ở `tests/common/scissor_probe.rs` (nạp bằng `#[path]`). `Clean` ⇒ in `PASS`;
//!    `KnownLeak` ⇒ in một dòng `SKIPPED-CAPABILITY: msaa-scissor-leak` kèm bốn bằng chứng của 3.9, test vẫn xanh;
//!    `Other` ⇒ đỏ.
//! 5. `msaa-edges` (b8, 6.3): nửa mặt phẳng và tam giác ngẫu nhiên (hạt giống cố định) vẽ ở 4 mẫu, so từng pixel với
//!    tham chiếu CPU của cạnh (`golden_cpu::edge_image`), dung sai 1/255. Adapter có vị trí mẫu khác bảng chuẩn thì đỏ:
//!    tham chiếu không áp được ở đó (b0 đo: llvmpipe LLVM 15 và 22, WARP đều đúng bảng).
//!
//! Hằng của `scissor_probe.rs` (không gọi mã engine nên giữ bản riêng) được đối chiếu với tham chiếu CPU ở
//! `probe_constants_match_the_cpu_reference`.
//!
//! Hạn chót: mỗi test GPU giữ `test_gpu()` tới cuối test. Watchdog của nó bật trước khi chờ khoá và chuyển sang pha
//! chạy khi đã giữ khoá, nên mọi lần chờ đọc GPU không hạn trong `scissor_probe::render` (và `request_device`) nằm
//! trong hạn `TEST_DEADLINE_SECS`; quá hạn thì in `HANG:` rồi `abort()` (`gpu/lock.rs`, `test_gpu`). Không cần
//! `test_watchdog()`: test không gọi `lock_gpu` lần nữa.
//!
//! Hai test `#[ignore]` là ca cố ý đỏ, ngoài cổng merge (cổng không bao giờ chạy `--ignored`): chạy riêng, đúng một
//! test mỗi lượt, để chứng minh phép kiểm biết đỏ (mục 10 ghi lệnh và kết quả).

use scissor_probe::{
    Draw, LEVEL_TOLERANCE, Leak, PixelRect, SCISSOR_CASES, SRGB_RESOLVE, ScissorReport,
    UNORM_RESOLVE, Verdict, classify_scene, line, probe_scissor, quad,
};

use crate::graphics::golden_cpu::{self, Convex, Encoding, STANDARD_POSITIONS};

/// Dùng chung tệp dò với test tích hợp (`tests/common`), không gọi mã engine. Test offscreen của crate
/// (`offscreen::msaa_tests`) dò qua chính module này: nạp tệp hai lần trong một crate là `clippy::duplicate_mod`.
#[path = "../../tests/common/scissor_probe.rs"]
pub(crate) mod scissor_probe;

/// Định dạng đích của bộ vẽ offscreen (`offscreen.rs` `FORMAT`, riêng tư nên nhắc lại ở đây).
const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// Định dạng phải có 4 mẫu và resolve: đích offscreen và định dạng sRGB của surface (3.1, 3.2).
const REQUIRED_FORMATS: [wgpu::TextureFormat; 2] = [
    wgpu::TextureFormat::Rgba8UnormSrgb,
    wgpu::TextureFormat::Bgra8UnormSrgb,
];

/// Định dạng chỉ in khả năng (surface không sRGB, đích 8 B/px của ca sát trần ở 7.1).
const REPORTED_FORMATS: [wgpu::TextureFormat; 4] = [
    wgpu::TextureFormat::Rgba8Unorm,
    wgpu::TextureFormat::Bgra8Unorm,
    wgpu::TextureFormat::Rgba16Float,
    wgpu::TextureFormat::Rgb10a2Unorm,
];

/// Một adapter đã mở device để dò.
struct Probe {
    /// `adapter="tên" backend=.. type=.. driver=".."` cho các dòng in.
    label: String,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
}

/// Mở device trên từng adapter khác nhau mà bộ vẽ offscreen có thể chọn: phần mềm trước, rồi mặc định. Thiếu adapter
/// phần mềm: lỗi nếu đặt `MACON_REQUIRE_GPU`, nếu không thì in `SKIPPED:` như các test GPU khác. Gọi khi đã giữ
/// `test_gpu()`.
fn probes() -> Vec<Probe> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let mut found: Vec<Probe> = Vec::new();
    for software in [true, false] {
        let adapter =
            match pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                force_fallback_adapter: software,
                ..Default::default()
            })) {
                Ok(adapter) => adapter,
                Err(e) if software => {
                    assert!(
                        std::env::var_os("MACON_REQUIRE_GPU").is_none(),
                        "MACON_REQUIRE_GPU set but no software adapter: {e}"
                    );
                    line(&format!("SKIPPED: no software adapter ({e})"));
                    continue;
                }
                Err(e) => {
                    line(&format!("NOTE msaa-probe: no default adapter ({e})"));
                    continue;
                }
            };
        let info = adapter.get_info();
        if found.iter().any(|p| {
            let seen = p.adapter.get_info();
            seen.name == info.name && seen.backend == info.backend
        }) {
            continue;
        }
        let label = format!(
            "adapter=\"{}\" backend={:?} type={:?} driver=\"{} {}\"",
            info.name, info.backend, info.device_type, info.driver, info.driver_info
        );
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
            .unwrap_or_else(|e| panic!("request_device on {label} failed: {e}"));
        found.push(Probe {
            label,
            adapter,
            device,
            queue,
        });
    }
    found
}

/// Cờ đa mẫu dạng `x4|resolve` (rỗng thì `none`).
fn msaa_flags(flags: wgpu::TextureFormatFeatureFlags) -> String {
    use wgpu::TextureFormatFeatureFlags as F;
    let names = [
        (F::MULTISAMPLE_X2, "x2"),
        (F::MULTISAMPLE_X4, "x4"),
        (F::MULTISAMPLE_X8, "x8"),
        (F::MULTISAMPLE_X16, "x16"),
        (F::MULTISAMPLE_RESOLVE, "resolve"),
    ];
    let set: Vec<&str> = names
        .iter()
        .filter(|(flag, _)| flags.contains(*flag))
        .map(|(_, name)| *name)
        .collect();
    if set.is_empty() {
        "none".to_owned()
    } else {
        set.join("|")
    }
}

/// Có 4 mẫu và resolve (điều kiện `msaa_supported` dự kiến ở 3.2).
fn x4_and_resolve(flags: wgpu::TextureFormatFeatureFlags) -> bool {
    flags.contains(
        wgpu::TextureFormatFeatureFlags::MULTISAMPLE_X4
            | wgpu::TextureFormatFeatureFlags::MULTISAMPLE_RESOLVE,
    )
}

/// Phép dò 1: khả năng định dạng. Định dạng bắt buộc thiếu 4 mẫu hoặc resolve là đỏ.
#[test]
fn msaa_formats_support_four_samples_and_resolve() {
    let _gpu = crate::gpu::test_gpu();
    for probe in probes() {
        let flags = |format| probe.adapter.get_texture_format_features(format).flags;
        let formats: Vec<String> = REQUIRED_FORMATS
            .iter()
            .chain(&REPORTED_FORMATS)
            .map(|&f| format!("{f:?}={}", msaa_flags(flags(f))))
            .collect();
        line(&format!(
            "MEASURED msaa-format {} {} transient_saves_memory={:?}",
            probe.label,
            formats.join(" "),
            probe.adapter.get_info().transient_saves_memory
        ));
        for format in REQUIRED_FORMATS {
            assert!(
                x4_and_resolve(
                    format
                        .guaranteed_format_features(wgpu::Features::empty())
                        .flags
                ),
                "{format:?}: wgpu không ghi 4 mẫu + resolve là bảo đảm của Core (3.1 sai?)"
            );
            assert!(
                x4_and_resolve(flags(format)),
                "{}: {format:?} thiếu 4 mẫu hoặc resolve: {}",
                probe.label,
                msaa_flags(flags(format))
            );
        }
    }
}

/// Đo vị trí 4 mẫu trên `probe`. Đích 16 × 8, `TARGET_FORMAT`; hàng `2i + trục` chỉ ghi mẫu `i` (mặt nạ pipeline
/// `1 << i`). Ở cột `k`, hình phủ từ mép trái (trục x) hoặc mép trên (trục y) của pixel tới `(k + 0,5)/16` pixel, phủ
/// trọn trục kia. Mẫu được phủ ⇒ pixel ra 137 (1/4 tuyến tính) thay vì 0. Vị trí của mẫu trên trục = cột đầu tiên được
/// phủ: mọi cột từ đó về sau phải được phủ, mọi cột trước không. Panic nếu không đúng (phép dò hỏng). Mức 1/4 mẫu lấy từ
/// tham chiếu CPU. Độ phân giải: kết quả `k` chỉ nói tọa độ nằm trong ô 1/16 px `[(k − 0,5)/16; (k + 0,5)/16)` (mép ô
/// tuỳ luật hoà của adapter), không phải tọa độ chính xác: `5,75/16` và `6/16` đều cho `6` (WP-PATH 3.14, tiền đề 1).
fn sample_positions(probe: &Probe) -> [(u32, u32); 4] {
    sample_positions_on(&probe.device, &probe.queue, &probe.label)
}

/// [`sample_positions`] trên một device bất kỳ, `label` cho thông báo lỗi: test path (`offscreen::path_msaa_tests`, WP-PATH
/// 3.14) dò trên chính device của bộ vẽ trước khi so G-1. Người gọi giữ khoá GPU.
pub(crate) fn sample_positions_on(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
) -> [(u32, u32); 4] {
    let quarter = golden_cpu::resolve_levels(Encoding::Srgb)[0];
    let (width, height) = (16_u32, 8_u32);
    let draws: Vec<Draw> = (0..8_u32)
        .map(|row| {
            let (sample, axis_y) = (row / 2, row % 2 == 1);
            let triangles = (0..width)
                .flat_map(|k| {
                    let (x, y, reach) = (k as f32, row as f32, (k as f32 + 0.5) / 16.0);
                    if axis_y {
                        quad(x, y, x + 1.0, y + reach)
                    } else {
                        quad(x, y, x + reach, y + 1.0)
                    }
                })
                .collect();
            Draw {
                mask: 1 << sample,
                scissor: None,
                triangles,
            }
        })
        .collect();
    let pixels = scissor_probe::render(device, queue, TARGET_FORMAT, (width, height), 4, &draws);
    let mut found = [(0, 0); 4];
    for row in 0..height {
        let covered: Vec<bool> = (0..width)
            .map(|k| {
                let p = pixels[(row * width + k) as usize];
                assert!(
                    p[..3] == [0; 3]
                        || p[..3]
                            .iter()
                            .all(|c| c.abs_diff(quarter) <= golden_cpu::LEVEL_TOLERANCE),
                    "{label}: vị trí mẫu, hàng {row} cột {k} = {p:?}: không phải 0 hay 1/4 mẫu"
                );
                p[0] != 0
            })
            .collect();
        let first = covered.iter().position(|&c| c).unwrap_or_else(|| {
            panic!(
                "{label}: mẫu {} không nằm trong pixel theo trục {}",
                row / 2,
                if row % 2 == 1 { "y" } else { "x" }
            )
        });
        assert!(
            covered[first..].iter().all(|&c| c),
            "{label}: hàng {row} không đơn điệu: {covered:?}"
        );
        let slot = &mut found[(row / 2) as usize];
        if row % 2 == 1 {
            slot.1 = first as u32;
        } else {
            slot.0 = first as u32;
        }
    }
    found
}

/// Phép dò 2: vị trí 4 mẫu. Lệch bảng chuẩn chỉ in (`standard=no`); phép dò hỏng thì đỏ.
#[test]
fn four_sample_positions_are_measured() {
    let _gpu = crate::gpu::test_gpu();
    for probe in probes() {
        let found = sample_positions(&probe);
        let samples: Vec<String> = found
            .iter()
            .enumerate()
            .map(|(i, (x, y))| format!("sample{i}=({x},{y})"))
            .collect();
        line(&format!(
            "MEASURED msaa-positions {} {} unit=1/16 standard={}",
            probe.label,
            samples.join(" "),
            if golden_cpu::standard_positions_match(found) {
                "yes"
            } else {
                "no"
            }
        ));
    }
}

/// Vẽ 4 pixel, pixel `k` phủ `k + 1` mẫu trắng (mặt nạ pipeline), đọc về.
fn resolve_coverage(probe: &Probe, format: wgpu::TextureFormat) -> Vec<[u8; 4]> {
    let draws: Vec<Draw> = (0..4_u32)
        .map(|k| Draw {
            mask: (1 << (k + 1)) - 1,
            scissor: None,
            triangles: quad(k as f32, 0.0, k as f32 + 1.0, 1.0),
        })
        .collect();
    scissor_probe::render(&probe.device, &probe.queue, format, (4, 1), 4, &draws)
}

/// In kết quả resolve của `format` rồi đòi mỗi pixel `k`: RGB trong `expected[k]` ± 1, alpha 255. `expected`: mức của
/// tham chiếu CPU (`golden_cpu::resolve_levels`).
fn check_resolve(probe: &Probe, format: wgpu::TextureFormat, expected: [u8; 4]) {
    let got = resolve_coverage(probe, format);
    let text = |v: &[u8]| v.iter().map(u8::to_string).collect::<Vec<_>>().join(",");
    let red: Vec<u8> = got.iter().map(|p| p[0]).collect();
    line(&format!(
        "MEASURED msaa-resolve {} format={format:?} coverage_1_to_4={} expected={}+-1",
        probe.label,
        text(&red),
        text(&expected)
    ));
    for (k, (p, want)) in got.iter().zip(expected).enumerate() {
        assert!(
            p[..3]
                .iter()
                .all(|c| c.abs_diff(want) <= golden_cpu::LEVEL_TOLERANCE)
                && p[3] == 255,
            "{}: {format:?} phủ {}/4 mẫu = {p:?}, mong đợi {want} ± 1, alpha 255",
            probe.label,
            k + 1
        );
    }
}

/// Phép dò 3: resolve của định dạng sRGB là trung bình tuyến tính; `Rgba8Unorm` (nếu có 4 mẫu) trung bình thẳng.
#[test]
fn four_sample_resolve_of_srgb_is_linear() {
    let _gpu = crate::gpu::test_gpu();
    for probe in probes() {
        for format in REQUIRED_FORMATS {
            check_resolve(&probe, format, golden_cpu::resolve_levels(Encoding::Srgb));
        }
        let unorm = wgpu::TextureFormat::Rgba8Unorm;
        if x4_and_resolve(probe.adapter.get_texture_format_features(unorm).flags) {
            check_resolve(&probe, unorm, golden_cpu::resolve_levels(Encoding::Unorm));
        }
    }
}

/// Cố ý đỏ (ngoài cổng): kỳ vọng SAI rằng resolve sRGB lấy trung bình trên mã đã mã hoá (64/128/191), như định dạng
/// `Unorm`. Phải đỏ ở `assert` của `check_resolve` ngay pixel đầu tiên (137 so với 64).
#[test]
#[ignore = "cố ý đỏ: kỳ vọng resolve sRGB sai"]
fn srgb_resolve_averages_encoded_codes() {
    let _gpu = crate::gpu::test_gpu();
    for probe in probes() {
        check_resolve(
            &probe,
            TARGET_FORMAT,
            golden_cpu::resolve_levels(Encoding::Unorm),
        );
    }
}

/// Hằng của phép dò dùng chung (`tests/common/scissor_probe.rs`, giữ bản riêng vì không gọi mã engine) khớp tham chiếu CPU:
/// mỗi mức resolve 1..4 mẫu cách mức tính được tối đa [`golden_cpu::LEVEL_TOLERANCE`] (hằng sRGB 2/4 là 187, giá trị đo trên
/// llvmpipe; tính được 187,52 → 188), cùng dung sai, và `resolve_levels` của phép dò trả đúng hằng của định dạng.
#[test]
fn probe_constants_match_the_cpu_reference() {
    use wgpu::TextureFormat as F;
    for (name, constants, encoding) in [
        ("SRGB_RESOLVE", SRGB_RESOLVE, Encoding::Srgb),
        ("UNORM_RESOLVE", UNORM_RESOLVE, Encoding::Unorm),
    ] {
        let computed = golden_cpu::resolve_levels(encoding);
        for (k, (constant, level)) in constants.iter().zip(computed).enumerate() {
            assert!(
                constant.abs_diff(level) <= golden_cpu::LEVEL_TOLERANCE,
                "{name}[{k}] = {constant}, tham chiếu CPU {level} ({} mẫu, {encoding:?})",
                k + 1
            );
        }
    }
    assert_eq!(LEVEL_TOLERANCE, golden_cpu::LEVEL_TOLERANCE);
    for (format, constants) in [
        (F::Rgba8UnormSrgb, SRGB_RESOLVE),
        (F::Bgra8UnormSrgb, SRGB_RESOLVE),
        (F::Rgba8Unorm, UNORM_RESOLVE),
        (F::Bgra8Unorm, UNORM_RESOLVE),
    ] {
        assert_eq!(
            scissor_probe::resolve_levels(format),
            constants,
            "{format:?}"
        );
    }
}

/// PRNG tất định (xorshift64*), như các test ngẫu nhiên khác của crate.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 16) % n
    }

    /// Số nguyên trong `[lo, hi]`.
    fn within(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.below((hi - lo + 1) as u64) as i64
    }
}

/// Hạt giống của bộ cạnh ngẫu nhiên.
const EDGE_SEED: u64 = 0x5eed_0b08_ed6e_0001;
/// Số ảnh nửa mặt phẳng (32 × 32, mỗi ảnh một đường) và số ảnh tam giác (64 × 64, 16 ô 16 × 16, mỗi ô một tam giác) mỗi
/// định dạng.
const HALF_PLANES: usize = 48;
const TRIANGLE_IMAGES: usize = 16;

/// Một điểm lưới 1/16 trên biên hình vuông `[lo, hi]²`, ở cạnh `side` (0 trên, 1 phải, 2 dưới, 3 trái).
fn border_point(rng: &mut Rng, side: u64, lo: i64, hi: i64) -> golden_cpu::UnitPoint {
    let t = rng.within(lo, hi);
    match side {
        0 => [t, lo],
        1 => [hi, t],
        2 => [t, hi],
        _ => [lo, t],
    }
}

/// Nửa mặt phẳng ngẫu nhiên trên đích `size` (cạnh là lũy thừa của 2, để đỉnh đổi sang toạ độ chuẩn hoá không làm tròn):
/// đường nối hai điểm lưới trên hai cạnh khác nhau của chính đích `[0, size]²` (pixel), phía `edge > 0`. Đỉnh không ra
/// ngoài khung nhìn: GPU cắt hình vượt khung nhìn bằng số thực, đỉnh mới lệch lưới rồi bị làm tròn về lưới 1/256 của bộ
/// dựng hình, nên cạnh dịch tới ~0,002 pixel (lượt đầu trên llvmpipe: một mẫu cách cạnh 0,0002 pixel đổi phía). Trả hình
/// và ảnh tham chiếu; bỏ (đếm vào `ties`) mọi ca có mẫu nằm đúng trên đường.
fn random_half_plane(
    rng: &mut Rng,
    size: u32,
    encoding: Encoding,
    ties: &mut usize,
) -> (Convex, Vec<(u8, u32)>) {
    let unit = golden_cpu::SAMPLE_UNIT;
    let (lo, hi) = (0, i64::from(size) * unit);
    loop {
        let side = rng.below(4);
        let other = (side + 1 + rng.below(3)) % 4;
        let (p, q) = (
            border_point(rng, side, lo, hi),
            border_point(rng, other, lo, hi),
        );
        if p == q {
            continue;
        }
        let shape = golden_cpu::half_plane(p, q, lo, hi);
        if shape.0.len() < 3 {
            // Đường chạy dọc biên, phía `edge > 0` không có góc nào: không có hình.
            continue;
        }
        match golden_cpu::edge_image(
            std::slice::from_ref(&shape),
            (size, size),
            STANDARD_POSITIONS,
            encoding,
        ) {
            Some(reference) => return (shape, reference),
            None => *ties += 1,
        }
    }
}

/// Tam giác ngẫu nhiên trong ô 16 × 16 pixel có gốc `(cx, cy)` (pixel), đỉnh ở lưới 1/16, không suy biến, không mẫu nào
/// của ô nằm đúng trên cạnh (ca hoà bị bỏ, đếm vào `ties`).
fn random_triangle(rng: &mut Rng, (cx, cy): (u32, u32), ties: &mut usize) -> Convex {
    let unit = golden_cpu::SAMPLE_UNIT;
    let (x0, y0) = (i64::from(cx) * unit, i64::from(cy) * unit);
    let span = 16 * unit;
    loop {
        let v = [(); 3].map(|()| [x0 + rng.within(0, span), y0 + rng.within(0, span)]);
        let area =
            (v[1][0] - v[0][0]) * (v[2][1] - v[0][1]) - (v[1][1] - v[0][1]) * (v[2][0] - v[0][0]);
        if area == 0 {
            continue;
        }
        let shape = Convex(v.to_vec());
        let tie = (cy..cy + 16)
            .any(|y| (cx..cx + 16).any(|x| shape.sample_mask(x, y, STANDARD_POSITIONS).is_none()));
        if !tie {
            return shape;
        }
        *ties += 1;
    }
}

/// Đỉnh pixel của đa giác lồi `shape`, chia quạt từ đỉnh đầu. Cạnh trong của quạt đi qua đích; luật raster của GPU phủ mỗi
/// mẫu trên cạnh chung đúng một lần, và hai tam giác đều trắng, không trộn, nên hợp vẫn là đa giác.
fn fan(shape: &Convex) -> Vec<[f32; 2]> {
    let pixels = shape.pixels();
    (1..pixels.len() - 1)
        .flat_map(|i| [pixels[0], pixels[i], pixels[i + 1]])
        .collect()
}

/// So ảnh GPU (`pixels`, trắng trên nền đen nên thứ tự kênh không quan trọng) với ảnh tham chiếu: RGB lệch tối đa
/// [`golden_cpu::LEVEL_TOLERANCE`], alpha 255. Trả (số pixel phủ một phần, lệch lớn nhất).
fn compare_edges(
    what: &str,
    size: u32,
    pixels: &[[u8; 4]],
    reference: &[(u8, u32)],
) -> (usize, u8) {
    assert_eq!(pixels.len(), reference.len(), "{what}: cỡ ảnh");
    let (mut partial, mut worst) = (0, 0);
    for (i, (p, &(want, covered))) in pixels.iter().zip(reference).enumerate() {
        let diff = p[..3].iter().map(|c| c.abs_diff(want)).max().unwrap_or(0);
        assert!(
            diff <= golden_cpu::LEVEL_TOLERANCE && p[3] == 255,
            "{what}: pixel ({}, {}) = {p:?}, tham chiếu CPU {want} ({covered}/4 mẫu) ± {}",
            i as u32 % size,
            i as u32 / size,
            golden_cpu::LEVEL_TOLERANCE
        );
        partial += usize::from((1..4).contains(&covered));
        worst = worst.max(diff);
    }
    (partial, worst)
}

/// 6.3: tham chiếu CPU của cạnh khớp GPU ở 4 mẫu. Trên mỗi adapter: vị trí mẫu đo được phải là tập bảng chuẩn, thứ tự chỉ
/// số mẫu tuỳ ý (`golden_cpu::standard_positions_match`; không thì tham chiếu không áp được: đỏ); rồi [`HALF_PLANES`] nửa mặt phẳng và `16 ×` [`TRIANGLE_IMAGES`] tam giác ngẫu nhiên
/// (hạt giống [`EDGE_SEED`]), trắng trên nền đen, vẽ ở 4 mẫu bằng wgpu thuần, so từng pixel với `golden_cpu::edge_image`,
/// dung sai 1/255: sRGB (trung bình tuyến tính, cả `Rgba8UnormSrgb` và `Bgra8UnormSrgb`) và `Rgba8Unorm` nếu có 4 mẫu.
#[test]
fn edges_match_the_cpu_reference_at_four_samples() {
    let _gpu = crate::gpu::test_gpu();
    for probe in probes() {
        let found = sample_positions(&probe);
        assert!(
            golden_cpu::standard_positions_match(found),
            "{}: vị trí 4 mẫu {found:?} khác tập bảng chuẩn {STANDARD_POSITIONS:?} của tham chiếu CPU",
            probe.label
        );
        let unorm = wgpu::TextureFormat::Rgba8Unorm;
        let mut formats = vec![
            (wgpu::TextureFormat::Rgba8UnormSrgb, Encoding::Srgb),
            (wgpu::TextureFormat::Bgra8UnormSrgb, Encoding::Srgb),
        ];
        if x4_and_resolve(probe.adapter.get_texture_format_features(unorm).flags) {
            formats.push((unorm, Encoding::Unorm));
        }
        for (format, encoding) in formats {
            let mut rng = Rng(EDGE_SEED);
            let (mut ties, mut partial, mut worst, mut pixels) = (0, 0, 0, 0);
            for i in 0..HALF_PLANES {
                let (shape, reference) = random_half_plane(&mut rng, 32, encoding, &mut ties);
                let draws = [Draw {
                    mask: !0,
                    scissor: None,
                    triangles: fan(&shape),
                }];
                let got =
                    scissor_probe::render(&probe.device, &probe.queue, format, (32, 32), 4, &draws);
                let what = format!(
                    "{} {format:?} seed={EDGE_SEED:#x} nửa mặt phẳng {i} {:?}",
                    probe.label, shape.0
                );
                let (p, w) = compare_edges(&what, 32, &got, &reference);
                (partial, worst, pixels) = (partial + p, worst.max(w), pixels + got.len());
            }
            for i in 0..TRIANGLE_IMAGES {
                let shapes: Vec<Convex> = (0..16)
                    .map(|cell| {
                        random_triangle(&mut rng, (cell % 4 * 16, cell / 4 * 16), &mut ties)
                    })
                    .collect();
                let reference =
                    golden_cpu::edge_image(&shapes, (64, 64), STANDARD_POSITIONS, encoding);
                assert!(reference.is_some(), "ô rời nhau: không hoà ở ô khác");
                let reference = reference.unwrap_or_default();
                let draws = [Draw {
                    mask: !0,
                    scissor: None,
                    triangles: shapes.iter().flat_map(Convex::pixels).collect(),
                }];
                let got =
                    scissor_probe::render(&probe.device, &probe.queue, format, (64, 64), 4, &draws);
                let what = format!(
                    "{} {format:?} seed={EDGE_SEED:#x} ảnh tam giác {i}",
                    probe.label
                );
                let (p, w) = compare_edges(&what, 64, &got, &reference);
                (partial, worst, pixels) = (partial + p, worst.max(w), pixels + got.len());
            }
            line(&format!(
                "MEASURED msaa-edges {} format={format:?} seed={EDGE_SEED:#x} half_planes={HALF_PLANES} \
                 triangles={} rejected_ties={ties} pixels={pixels} partial_pixels={partial} max_diff={worst}",
                probe.label,
                16 * TRIANGLE_IMAGES
            ));
            assert!(partial > 1000, "bộ cạnh quá ít pixel mép: {partial}");
        }
    }
}

/// Dòng `MEASURED msaa-scissor` của một adapter.
fn report_scissor(probe: &Probe, report: &ScissorReport) {
    let (result, detail) = match &report.verdict {
        Verdict::Clean => ("clean", String::new()),
        Verdict::KnownLeak => ("known-leak", String::new()),
        Verdict::Other(d) => ("other", format!(" detail=\"{d}\"")),
    };
    line(&format!(
        "MEASURED msaa-scissor {} result={result} top_row={} left_column={} corner={} values={} scenes={}{detail}",
        probe.label,
        report.leak.top_row,
        report.leak.left_column,
        report.leak.corner,
        report.leak.values_text(),
        report.scenes,
    ));
}

/// Phép dò 4 (thuộc cổng): scissor 4 mẫu `Clean` hoặc `KnownLeak`, đỏ với `Other`. Adapter sạch: in `PASS
/// msaa-scissor-exact`. Adapter lọt: phần "scissor đúng ở 4 mẫu" được bỏ qua bằng đúng một dòng
/// `SKIPPED-CAPABILITY: msaa-scissor-leak` cho test này, kèm bốn bằng chứng của 3.9.
#[test]
fn scissor_probe_is_clean_or_the_known_leak() {
    const TEST: &str = "gpu::msaa_probe_tests::scissor_probe_is_clean_or_the_known_leak";
    let _gpu = crate::gpu::test_gpu();
    let mut leaking = Vec::new();
    for probe in probes() {
        // Bằng chứng 4: `probe_scissor` đòi mọi cảnh 1 mẫu đúng từng pixel trước khi vẽ 4 mẫu.
        let report = probe_scissor(&probe.device, &probe.queue, TARGET_FORMAT);
        report_scissor(&probe, &report);
        match &report.verdict {
            Verdict::Clean => line(&format!(
                "PASS msaa-scissor-exact test={TEST} {} scenes={}",
                probe.label, report.scenes
            )),
            Verdict::KnownLeak => {
                // Bằng chứng 3 (ở mức phép dò): `classify_scene` đã đòi mọi pixel lệch nằm ở hàng/cột kề trên-trái.
                assert!(report.leak.total() > 0);
                leaking.push(format!(
                    "{} probe=known-leak top_row={} left_column={} corner={} values={}",
                    probe.label,
                    report.leak.top_row,
                    report.leak.left_column,
                    report.leak.corner,
                    report.leak.values_text()
                ));
            }
            Verdict::Other(detail) => panic!(
                "{}: scissor 4 mẫu lệch kiểu chưa biết (không phải chỉ hàng trên/cột trái): {detail}",
                probe.label
            ),
        }
    }
    if !leaking.is_empty() {
        let scenes = SCISSOR_CASES.len() * 2;
        line(&format!(
            "SKIPPED-CAPABILITY: msaa-scissor-leak test={TEST} skipped=exact-scissor-at-4-samples {} \
             evidence: (1) probe ran in this run on this adapter and returned known-leak, not decided by name; \
             (2) this line names the test, the adapter and the leaked pixels of the top row and left column; \
             (3) every deviating pixel of the {scenes} probe scenes lies in the adjacent top row or left column \
             at a 1-3 sample coverage level {:?} +-{LEVEL_TOLERANCE} \
             (asserted by this test; the engine scenes on the direct path are checked by \
             offscreen::msaa_tests::x4_scissor_leak_is_only_the_top_row_and_left_column); (4) all {scenes} scenes are exact at 1 sample, asserted before the 4-sample part",
            leaking.join(" | "),
            &scissor_probe::resolve_levels(TARGET_FORMAT)[..3]
        ));
    }
}

/// Cố ý đỏ (ngoài cổng, 3.9): đòi scissor 4 mẫu `Clean`. Trên adapter lọt (llvmpipe home1) phải đỏ ở `assert_eq!`
/// dưới đây. Lệnh: `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- --ignored --exact
/// gpu::msaa_probe_tests::scissor_is_exact_at_four_samples --nocapture`.
#[test]
#[ignore = "cố ý đỏ khi scissor lọt"]
fn scissor_is_exact_at_four_samples() {
    let _gpu = crate::gpu::test_gpu();
    for probe in probes() {
        let report = probe_scissor(&probe.device, &probe.queue, TARGET_FORMAT);
        report_scissor(&probe, &report);
        assert_eq!(
            report.verdict,
            Verdict::Clean,
            "{}: scissor 4 mẫu không đúng từng pixel ({:?})",
            probe.label,
            report.leak
        );
    }
}

// Bộ phân loại trên CPU (không cần GPU): biết nhận đúng và biết đỏ.

/// Ảnh đúng của một cảnh scissor 32 × 32: trắng trong `rect`, đen ngoài.
fn exact_scene(rect: PixelRect) -> Vec<[u8; 4]> {
    (0..32 * 32)
        .map(|i| {
            if rect.contains(i % 32, i / 32) {
                [255; 4]
            } else {
                [0, 0, 0, 255]
            }
        })
        .collect()
}

fn set(pixels: &mut [[u8; 4]], x: u32, y: u32, v: u8) {
    pixels[(y * 32 + x) as usize] = [v, v, v, 255];
}

/// Ô dùng cho test CPU.
const RECT: PixelRect = PixelRect::new(5, 7, 10, 6);

#[test]
fn classify_accepts_an_exact_scene() {
    let mut leak = Leak::default();
    assert_eq!(
        classify_scene(&exact_scene(RECT), (32, 32), RECT, SRGB_RESOLVE, &mut leak),
        Ok(())
    );
    assert_eq!(leak, Leak::default());
}

/// Kiểu lọt của mục 2.4: hàng trên và cột trái 187 (nửa), góc 137 (một phần tư).
#[test]
fn classify_counts_the_known_leak() {
    let mut pixels = exact_scene(RECT);
    for x in RECT.x..RECT.x + RECT.width {
        set(&mut pixels, x, RECT.y - 1, 187);
    }
    for y in RECT.y..RECT.y + RECT.height {
        set(&mut pixels, RECT.x - 1, y, 187);
    }
    set(&mut pixels, RECT.x - 1, RECT.y - 1, 137);
    let mut leak = Leak::default();
    assert_eq!(
        classify_scene(&pixels, (32, 32), RECT, SRGB_RESOLVE, &mut leak),
        Ok(())
    );
    assert_eq!((leak.top_row, leak.left_column, leak.corner), (10, 6, 1));
    assert_eq!(leak.values_text(), "137x1,187x16");
}

/// Clip lệch hẳn một pixel lên trên (hàng trên phủ đủ) không phải kiểu lọt đã biết.
#[test]
fn classify_rejects_a_clip_shifted_by_one_pixel() {
    let mut pixels = exact_scene(RECT);
    for x in RECT.x..RECT.x + RECT.width {
        set(&mut pixels, x, RECT.y - 1, 255);
    }
    assert!(classify_scene(&pixels, (32, 32), RECT, SRGB_RESOLVE, &mut Leak::default()).is_err());
}

#[test]
fn classify_rejects_a_leak_below_or_right() {
    let mut below = exact_scene(RECT);
    set(&mut below, RECT.x, RECT.y + RECT.height, 187);
    assert!(classify_scene(&below, (32, 32), RECT, SRGB_RESOLVE, &mut Leak::default()).is_err());
    let mut right = exact_scene(RECT);
    set(&mut right, RECT.x + RECT.width, RECT.y, 187);
    assert!(classify_scene(&right, (32, 32), RECT, SRGB_RESOLVE, &mut Leak::default()).is_err());
}

#[test]
fn classify_rejects_a_partial_pixel_inside() {
    let mut pixels = exact_scene(RECT);
    set(&mut pixels, RECT.x, RECT.y, 187);
    assert!(classify_scene(&pixels, (32, 32), RECT, SRGB_RESOLVE, &mut Leak::default()).is_err());
}

/// Xám đúng hàng trên/cột trái nhưng không phải mức phủ từng phần của đích sRGB (137/187/225 ± 1) thì không phải kiểu
/// lọt đã biết: bộ phân loại trả `Err`, phép dò ra `Other`.
#[test]
fn classify_rejects_a_leak_at_an_invalid_coverage_level() {
    for v in [1, 100, 160, 200, 240] {
        let mut top = exact_scene(RECT);
        set(&mut top, RECT.x + 2, RECT.y - 1, v);
        assert!(
            classify_scene(&top, (32, 32), RECT, SRGB_RESOLVE, &mut Leak::default()).is_err(),
            "hàng trên = {v}"
        );
        let mut left = exact_scene(RECT);
        set(&mut left, RECT.x - 1, RECT.y + 2, v);
        assert!(
            classify_scene(&left, (32, 32), RECT, SRGB_RESOLVE, &mut Leak::default()).is_err(),
            "cột trái = {v}"
        );
    }
    // Biên ± 1 của các mức vẫn nhận (WARP đo 188 cho 2/4 mẫu).
    for v in [136, 138, 186, 188, 224, 226] {
        let mut pixels = exact_scene(RECT);
        set(&mut pixels, RECT.x + 2, RECT.y - 1, v);
        let mut leak = Leak::default();
        assert_eq!(
            classify_scene(&pixels, (32, 32), RECT, SRGB_RESOLVE, &mut leak),
            Ok(()),
            "hàng trên = {v}"
        );
        assert_eq!(leak.top_row, 1);
    }
}

/// Ảnh rỗng, thiếu hoặc thừa pixel so với cỡ đích là lỗi, không phải "không lọt".
#[test]
fn classify_rejects_an_image_of_the_wrong_size() {
    let full = exact_scene(RECT);
    for pixels in [&full[..0], &full[..32 * 31], &full[..full.len() - 1]] {
        assert!(
            classify_scene(pixels, (32, 32), RECT, SRGB_RESOLVE, &mut Leak::default()).is_err(),
            "{} pixel",
            pixels.len()
        );
    }
    let mut extra = full.clone();
    extra.push([0, 0, 0, 255]);
    assert!(classify_scene(&extra, (32, 32), RECT, SRGB_RESOLVE, &mut Leak::default()).is_err());
}
