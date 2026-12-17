//! WP-MSAA b0 (chỉ test; `changes/WP-MSAA.md` 3.9, mục 5): dò khả năng 4 mẫu của adapter bằng wgpu thuần, không gọi
//! và không đổi mã sản phẩm. Mỗi phép dò chạy trên từng adapter mà bộ vẽ offscreen có thể chọn (cùng yêu cầu như
//! `OffscreenRenderer::new`: `force_fallback_adapter` bật và tắt, bỏ trùng theo tên và backend) và in một dòng ổn định
//! `MEASURED msaa-<phép dò> adapter="..." backend=...`, ghi thẳng vào stderr nên đọc được trong log CI cả khi không có
//! `--nocapture` (lavapipe ở job `gpu-linux`, WARP ở job `check` Windows):
//!
//! 1. `msaa-format`: cờ khả năng của các định dạng; `Rgba8UnormSrgb` (đích offscreen, `offscreen.rs` `FORMAT`) và
//!    `Bgra8UnormSrgb` (định dạng sRGB thường gặp của surface) phải có `MULTISAMPLE_X4` và `MULTISAMPLE_RESOLVE`
//!    (WebGPU Core bảo đảm, 3.1); định dạng khác chỉ in.
//! 2. `msaa-positions`: vị trí từng mẫu (đơn vị 1/16 pixel), so với bảng chuẩn (6, 2), (14, 6), (2, 10), (10, 14).
//!    Lệch bảng chuẩn là phát hiện, chỉ in; mẫu không định vị được (ngoài pixel, không đơn điệu) là phép dò hỏng.
//! 3. `msaa-resolve`: phủ 1/4..4/4 mẫu màu trắng trên nền đen; sRGB phải ra 137/187/225/255 ± 1 (trung bình tuyến
//!    tính), `Unorm` 64/128/191/255 ± 1.
//! 4. `msaa-scissor`: phép dò ở `tests/common/scissor_probe.rs` (nạp bằng `#[path]`). `Clean` ⇒ in `PASS`;
//!    `KnownLeak` ⇒ in một dòng `SKIPPED-CAPABILITY: msaa-scissor-leak` kèm bốn bằng chứng của 3.9, test vẫn xanh;
//!    `Other` ⇒ đỏ.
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

/// Vị trí chuẩn của 4 mẫu, đơn vị 1/16 pixel, theo chỉ số mẫu (6.3).
const STANDARD_POSITIONS: [(u32, u32); 4] = [(6, 2), (14, 6), (2, 10), (10, 14)];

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
/// phủ: mọi cột từ đó về sau phải được phủ, mọi cột trước không. Panic nếu không đúng (phép dò hỏng).
fn sample_positions(probe: &Probe) -> [(u32, u32); 4] {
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
    let pixels = scissor_probe::render(
        &probe.device,
        &probe.queue,
        TARGET_FORMAT,
        (width, height),
        4,
        &draws,
    );
    let mut found = [(0, 0); 4];
    for row in 0..height {
        let covered: Vec<bool> = (0..width)
            .map(|k| {
                let p = pixels[(row * width + k) as usize];
                assert!(
                    p[..3] == [0; 3]
                        || p[..3]
                            .iter()
                            .all(|c| c.abs_diff(SRGB_RESOLVE[0]) <= LEVEL_TOLERANCE),
                    "{}: vị trí mẫu, hàng {row} cột {k} = {p:?}: không phải 0 hay 1/4 mẫu",
                    probe.label
                );
                p[0] != 0
            })
            .collect();
        let first = covered.iter().position(|&c| c).unwrap_or_else(|| {
            panic!(
                "{}: mẫu {} không nằm trong pixel theo trục {}",
                probe.label,
                row / 2,
                if row % 2 == 1 { "y" } else { "x" }
            )
        });
        assert!(
            covered[first..].iter().all(|&c| c),
            "{}: hàng {row} không đơn điệu: {covered:?}",
            probe.label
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
            if found == STANDARD_POSITIONS {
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

/// In kết quả resolve của `format` rồi đòi mỗi pixel `k`: RGB trong `expected[k]` ± 1, alpha 255.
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
            p[..3].iter().all(|c| c.abs_diff(want) <= LEVEL_TOLERANCE) && p[3] == 255,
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
            check_resolve(&probe, format, SRGB_RESOLVE);
        }
        let unorm = wgpu::TextureFormat::Rgba8Unorm;
        if x4_and_resolve(probe.adapter.get_texture_format_features(unorm).flags) {
            check_resolve(&probe, unorm, UNORM_RESOLVE);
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
        check_resolve(&probe, TARGET_FORMAT, UNORM_RESOLVE);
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
