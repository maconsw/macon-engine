//! Backend đồ hoạ mà engine xin của wgpu: trên Windows thử DX12 trước (changes/WIN-DX12.md), nơi khác theo mặc định của
//! wgpu. Biến môi trường `WGPU_BACKEND` luôn thắng; các biến `WGPU_*` khác không được đọc.

use crate::error::Error;

/// Luật chọn adapter của phép dò scissor trong test tích hợp (chúng không gọi được hàm nội bộ ở đây); đối chiếu với engine
/// ở `tests::the_test_probe_picks_adapters_like_the_engine`.
#[cfg(test)]
#[path = "../../tests/common/probe_backend.rs"]
#[allow(dead_code)]
mod probe_backend;

/// Mở adapter cho mã sản phẩm: chạy `request` trên instance của từng lượt thử (`attempts`) cho tới khi có adapter dùng được
/// (`first_usable`). `software`: người gọi xin adapter phần mềm.
pub(crate) fn open_adapter<T>(
    software: bool,
    mut request: impl FnMut(&wgpu::Instance) -> Result<(T, wgpu::Adapter), Error>,
) -> Result<(T, wgpu::Adapter), Error> {
    let attempts = attempts(wgpu::Backends::from_env(), cfg!(windows))?;
    first_usable(&attempts, software, |backends| {
        let (value, adapter) = request(&wgpu::Instance::new(descriptor(backends)))?;
        let kind = adapter.get_info().device_type;
        Ok(((value, adapter), kind))
    })
}

/// Các tập backend thử lần lượt, khi `WGPU_BACKEND` cho tập `chosen` (`None`: biến không đặt).
fn attempts(chosen: Option<wgpu::Backends>, windows: bool) -> Result<Vec<wgpu::Backends>, Error> {
    match chosen {
        Some(backends) if backends.is_empty() => Err(Error::NoAdapter(
            "WGPU_BACKEND names no known backend (use vulkan, dx12, metal or gl)".into(),
        )),
        Some(backends) => Ok(vec![backends]),
        // DX12 có instance riêng: được dùng thì không nạp driver Vulkan (rò bộ nhớ theo khung, changes/SOAK-RSS.md).
        None if windows => Ok(vec![
            wgpu::Backends::DX12,
            wgpu::Backends::VULKAN,
            wgpu::Backends::GL,
        ]),
        None => Ok(vec![wgpu::Backends::default()]),
    }
}

/// Kết quả đầu tiên dùng được của `open` trên `attempts`. Adapter phần mềm mà người gọi không xin (`software` tắt) chỉ là dự
/// phòng: Windows luôn có WARP cho DX12, nó không được che GPU thật mà Vulkan thấy. Đang giữ dự phòng thì chỉ lượt Vulkan
/// được thay nó: wgpu gán mọi adapter GL là `Other`/`IntegratedGpu`, và GL dưới 4.3 có thể không tạo được device của engine.
/// Mọi lượt đều lỗi thì trả lỗi duy nhất nguyên vẹn, hoặc `Error::NoAdapter` gộp lý do của từng lượt.
fn first_usable<T>(
    attempts: &[wgpu::Backends],
    software: bool,
    mut open: impl FnMut(wgpu::Backends) -> Result<(T, wgpu::DeviceType), Error>,
) -> Result<T, Error> {
    let mut spare = None;
    let mut errors = Vec::new();
    for &backends in attempts {
        if spare.is_some() && backends != wgpu::Backends::VULKAN {
            break;
        }
        match open(backends) {
            Ok((value, kind)) if software || kind != wgpu::DeviceType::Cpu => return Ok(value),
            Ok((value, _)) => spare = spare.or(Some(value)),
            Err(e) => errors.push(e),
        }
    }
    if let Some(value) = spare {
        return Ok(value);
    }
    if errors.len() == 1 {
        return Err(errors.remove(0));
    }
    let reasons: Vec<_> = errors.iter().map(ToString::to_string).collect();
    Err(Error::NoAdapter(reasons.join("; ")))
}

/// Cấu hình instance chỉ có `backends`; tuỳ chọn khác giữ mặc định của wgpu.
fn descriptor(backends: wgpu::Backends) -> wgpu::InstanceDescriptor {
    wgpu::InstanceDescriptor {
        backends,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offscreen::{OffscreenConfig, OffscreenRenderer};
    use wgpu::{Backends, DeviceType};

    /// Ngoài Windows và không đặt biến: đúng một lượt, với cấu hình mặc định của wgpu.
    #[test]
    fn other_systems_keep_the_default_descriptor() {
        let got = attempts(None, false).expect("mặc định");
        assert_eq!(got, [Backends::default()]);
        let default = wgpu::InstanceDescriptor::new_without_display_handle();
        assert_eq!(format!("{:?}", descriptor(got[0])), format!("{default:?}"));
    }

    #[test]
    fn windows_tries_dx12_alone_then_vulkan_then_gl() {
        let got = attempts(None, true).expect("mặc định");
        assert_eq!(got, [Backends::DX12, Backends::VULKAN, Backends::GL]);
    }

    /// `WGPU_BACKEND` luôn thắng: một lượt, đúng tập đã nêu, không lùi về backend khác.
    #[test]
    fn a_choice_is_the_only_attempt_on_every_system() {
        for windows in [false, true] {
            for name in [
                "vulkan",
                "DX12",
                "gl, metal",
                "vulkan,dx12",
                "dx12,không-có",
            ] {
                let chosen = Backends::from_comma_list(name);
                let got = attempts(Some(chosen), windows).expect(name);
                assert_eq!(got, [chosen], "{name}, windows={windows}");
            }
        }
    }

    #[test]
    fn a_choice_without_a_known_backend_is_an_error() {
        for windows in [false, true] {
            for name in ["", "không-có", ",", "dx13"] {
                let got = attempts(Some(Backends::from_comma_list(name)), windows);
                assert!(
                    matches!(&got, Err(Error::NoAdapter(m)) if m.contains("WGPU_BACKEND")),
                    "{name:?}: {got:?}"
                );
            }
        }
    }

    /// Chạy `first_usable` trên các lượt của Windows; trả kết quả và số lượt đã mở. Như wgpu, một lượt nhiều backend ra
    /// adapter đầu tiên theo thứ tự Vulkan, DX12, GL.
    fn run(
        software: bool,
        dx12: Result<DeviceType, Error>,
        vulkan: Result<DeviceType, Error>,
        gl: Result<DeviceType, Error>,
    ) -> (Result<&'static str, Error>, usize) {
        let mut answers = [
            (Backends::VULKAN, "vulkan", Some(vulkan)),
            (Backends::DX12, "dx12", Some(dx12)),
            (Backends::GL, "gl", Some(gl)),
        ];
        let mut opened = 0;
        let windows = attempts(None, true).expect("mặc định");
        let result = first_usable(&windows, software, |set| {
            opened += 1;
            let mut error = None;
            for (backend, name, answer) in &mut answers {
                if set.contains(*backend) {
                    match answer.take().expect("mỗi backend được hỏi một lần") {
                        Ok(kind) => return Ok((*name, kind)),
                        Err(e) => error = error.or(Some(e)),
                    }
                }
            }
            Err(error.expect("lượt không có backend nào"))
        });
        (result, opened)
    }

    fn missing(what: &str) -> Result<DeviceType, Error> {
        Err(Error::NoAdapter(what.into()))
    }

    #[test]
    fn a_dx12_gpu_is_used_without_opening_other_backends() {
        for kind in [DeviceType::DiscreteGpu, DeviceType::IntegratedGpu] {
            let gpu = Ok(DeviceType::DiscreteGpu);
            let (got, opened) = run(false, Ok(kind), gpu, missing("gl"));
            assert!(matches!(got, Ok("dx12")), "{got:?}");
            assert_eq!(opened, 1);
        }
    }

    #[test]
    fn without_a_dx12_adapter_the_other_backends_are_used() {
        let gpu = || Ok(DeviceType::DiscreteGpu);
        let (got, _) = run(false, missing("dx12"), gpu(), gpu());
        assert!(matches!(got, Ok("vulkan")), "{got:?}");
        let (got, _) = run(false, missing("dx12"), missing("vulkan"), gpu());
        assert!(matches!(got, Ok("gl")), "{got:?}");
        let cpu = Ok(DeviceType::Cpu);
        let (got, _) = run(true, missing("dx12"), cpu, missing("gl"));
        assert!(matches!(got, Ok("vulkan")), "{got:?}");
    }

    /// DX12 luôn có WARP trên Windows: adapter phần mềm không được che GPU thật mà Vulkan thấy.
    #[test]
    fn a_software_dx12_adapter_yields_to_a_vulkan_gpu() {
        let (got, _) = run(
            false,
            Ok(DeviceType::Cpu),
            Ok(DeviceType::IntegratedGpu),
            missing("gl"),
        );
        assert!(matches!(got, Ok("vulkan")), "{got:?}");
    }

    /// Adapter GL luôn mang loại `Other`/`IntegratedGpu`, và GL dưới 4.3 có thể không tạo được device của engine (0 storage
    /// buffer): nó không được thắng adapter phần mềm đang giữ, và lượt GL không được mở.
    #[test]
    fn gl_does_not_replace_a_software_adapter() {
        for kind in [DeviceType::Other, DeviceType::IntegratedGpu] {
            let (got, opened) = run(false, Ok(DeviceType::Cpu), missing("vulkan"), Ok(kind));
            assert!(matches!(got, Ok("dx12")), "{got:?}");
            assert_eq!(opened, 2);
            // Không có DX12: Vulkan phần mềm đứng trước GL, như thứ tự của wgpu.
            let (got, _) = run(false, missing("dx12"), Ok(DeviceType::Cpu), Ok(kind));
            assert!(matches!(got, Ok("vulkan")), "{got:?}");
        }
    }

    #[test]
    fn a_software_dx12_adapter_is_used_when_nothing_better_exists() {
        for vulkan in [missing("vulkan"), Ok(DeviceType::Cpu)] {
            let (got, opened) = run(false, Ok(DeviceType::Cpu), vulkan, missing("gl"));
            assert!(matches!(got, Ok("dx12")), "{got:?}");
            assert_eq!(opened, 2);
        }
    }

    #[test]
    fn a_software_request_accepts_the_software_dx12_adapter_at_once() {
        let cpu = || Ok(DeviceType::Cpu);
        let (got, opened) = run(true, cpu(), cpu(), cpu());
        assert!(matches!(got, Ok("dx12")), "{got:?}");
        assert_eq!(opened, 1);
    }

    #[test]
    fn when_every_attempt_fails_the_error_names_each_reason() {
        let surface = Err(Error::Surface("no surface".into()));
        let (got, _) = run(false, missing("no dx12"), surface, missing("no gl"));
        assert!(
            matches!(&got, Err(Error::NoAdapter(m))
                if m.contains("no dx12") && m.contains("no surface") && m.contains("no gl")),
            "{got:?}"
        );
    }

    /// Phép dò của test tích hợp (`tests/common/probe_backend.rs`) mở đúng các lượt và chọn đúng adapter như engine, với mọi
    /// tổ hợp biến `WGPU_BACKEND`, hệ điều hành, yêu cầu phần mềm và adapter của từng backend.
    #[test]
    fn the_test_probe_picks_adapters_like_the_engine() {
        let kinds = [
            None,
            Some(DeviceType::Cpu),
            Some(DeviceType::IntegratedGpu),
            Some(DeviceType::Other),
        ];
        let choices = [
            None,
            Some(Backends::empty()),
            Some(Backends::VULKAN),
            Some(Backends::DX12),
            Some(Backends::GL),
            Some(Backends::DX12 | Backends::VULKAN),
        ];
        let flags = [(false, false), (false, true), (true, false), (true, true)];
        // 4 loại cho mỗi backend: mọi bộ ba.
        for case in 0..64 {
            let (vulkan, dx12, gl) = (kinds[case / 16], kinds[case / 4 % 4], kinds[case % 4]);
            // Như wgpu: trong một tập backend, adapter đầu tiên theo thứ tự Vulkan, DX12, GL.
            let answer = |set: Backends| {
                [
                    (Backends::VULKAN, vulkan),
                    (Backends::DX12, dx12),
                    (Backends::GL, gl),
                ]
                .into_iter()
                .filter(|&(backend, _)| set.contains(backend))
                .find_map(|(backend, kind)| Some((backend, kind?)))
            };
            for chosen in choices {
                for (windows, software) in flags {
                    let mut engine_opened = Vec::new();
                    let engine = attempts(chosen, windows).ok().and_then(|list| {
                        first_usable(&list, software, |set| {
                            engine_opened.push(set);
                            answer(set).ok_or_else(|| Error::NoAdapter("không có".into()))
                        })
                        .ok()
                    });
                    let mut probe_opened = Vec::new();
                    let probe = probe_backend::pick(chosen, windows, software, |set| {
                        probe_opened.push(set);
                        answer(set)
                    });
                    assert_eq!(
                        (probe, probe_opened),
                        (engine, engine_opened),
                        "{chosen:?}, windows={windows}, software={software}, {vulkan:?}/{dx12:?}/{gl:?}"
                    );
                }
            }
        }
    }

    /// Một lượt duy nhất (ngoài Windows, hoặc có `WGPU_BACKEND`): lỗi giữ nguyên loại và chuỗi.
    #[test]
    fn the_error_of_a_single_attempt_is_unchanged() {
        let got = first_usable::<()>(&[Backends::VULKAN], false, |_| {
            Err(Error::Surface("no surface".into()))
        });
        assert!(
            matches!(&got, Err(Error::Surface(m)) if m == "no surface"),
            "{got:?}"
        );
    }

    /// Adapter phần mềm thật. Trên Windows nó phải là của DX12 (WARP) khi `WGPU_BACKEND` không đặt.
    #[test]
    fn a_real_software_adapter_opens() {
        let _gpu = crate::gpu::test_gpu();
        let opened = open_adapter(true, |instance| {
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                force_fallback_adapter: true,
                ..Default::default()
            }))
            .map(|adapter| ((), adapter))
            .map_err(|e| Error::NoAdapter(e.to_string()))
        });
        let info = match opened {
            Ok(((), adapter)) => adapter.get_info(),
            Err(e) => {
                assert!(
                    std::env::var_os("MACON_REQUIRE_GPU").is_none(),
                    "MACON_REQUIRE_GPU: {e}"
                );
                println!("SKIPPED: no software adapter ({e})");
                return;
            }
        };
        assert_eq!(info.device_type, DeviceType::Cpu);
        if cfg!(windows) && Backends::from_env().is_none() {
            assert_eq!(info.backend, wgpu::Backend::Dx12);
        }
    }

    /// Nửa con của `the_environment_variable_reaches_the_renderer`.
    #[test]
    #[ignore = "chỉ chạy trong tiến trình con có WGPU_BACKEND"]
    fn child_creates_a_renderer() {
        let result = OffscreenRenderer::new(OffscreenConfig::new().with_prefer_software(true));
        println!("RESULT {:?}", result.err());
    }

    /// Biến môi trường thật, đọc ở tiến trình con (đặt biến trong tiến trình này cần `unsafe`). Hai giá trị đều không mở
    /// driver nào, nên tiến trình con không dùng GPU song song với test khác: `noop` hợp lệ nhưng không có adapter.
    #[test]
    fn the_environment_variable_reaches_the_renderer() {
        for (value, want) in [
            ("không-có", "WGPU_BACKEND"),
            ("noop", "vulkan not requested"),
        ] {
            let exe = std::env::current_exe().expect("current_exe");
            let out = std::process::Command::new(&exe)
                .args([
                    "--exact",
                    "gpu::backend::tests::child_creates_a_renderer",
                    "--ignored",
                    "--nocapture",
                ])
                .env("WGPU_BACKEND", value)
                .output()
                .expect("chạy tiến trình con");
            let text = String::from_utf8_lossy(&out.stdout);
            assert!(
                out.status.success()
                    && text.contains("RESULT Some(NoAdapter(")
                    && text.contains(want),
                "WGPU_BACKEND={value}: {text}\n{}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
    }
}
