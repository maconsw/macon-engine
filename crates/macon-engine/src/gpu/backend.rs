//! Backend đồ hoạ mà engine xin của wgpu: trên Windows thử DX12 trước (changes/WIN-DX12.md), nơi khác theo mặc định của
//! wgpu. Biến môi trường `WGPU_BACKEND` luôn thắng; các biến `WGPU_*` khác không được đọc.

use crate::error::Error;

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
            wgpu::Backends::default() - wgpu::Backends::DX12,
        ]),
        None => Ok(vec![wgpu::Backends::default()]),
    }
}

/// Kết quả đầu tiên dùng được của `open` trên `attempts`. Adapter phần mềm mà người gọi không xin (`software` tắt) chỉ là dự
/// phòng: Windows luôn có WARP cho DX12, nó không được che GPU thật mà chỉ backend khác thấy. Mọi lượt đều lỗi thì trả lỗi
/// duy nhất nguyên vẹn, hoặc `Error::NoAdapter` gộp lý do của từng lượt.
fn first_usable<T>(
    attempts: &[wgpu::Backends],
    software: bool,
    mut open: impl FnMut(wgpu::Backends) -> Result<(T, wgpu::DeviceType), Error>,
) -> Result<T, Error> {
    let mut spare = None;
    let mut errors = Vec::new();
    for &backends in attempts {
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
    fn windows_tries_dx12_alone_then_every_other_backend() {
        let got = attempts(None, true).expect("mặc định");
        assert_eq!(got, [Backends::DX12, Backends::all() - Backends::DX12]);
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

    /// Chạy `first_usable` trên hai lượt DX12 rồi phần còn lại; trả kết quả và số lượt đã mở.
    fn run(
        software: bool,
        dx12: Result<DeviceType, Error>,
        rest: Result<DeviceType, Error>,
    ) -> (Result<&'static str, Error>, usize) {
        let mut answers = vec![rest.map(|k| ("rest", k)), dx12.map(|k| ("dx12", k))];
        let mut opened = 0;
        let result = first_usable(
            &[Backends::DX12, Backends::all() - Backends::DX12],
            software,
            |_| {
                opened += 1;
                answers.pop().expect("không quá hai lượt")
            },
        );
        (result, opened)
    }

    fn missing(what: &str) -> Result<DeviceType, Error> {
        Err(Error::NoAdapter(what.into()))
    }

    #[test]
    fn a_dx12_gpu_is_used_without_opening_other_backends() {
        for kind in [DeviceType::DiscreteGpu, DeviceType::IntegratedGpu] {
            let (got, opened) = run(false, Ok(kind), Ok(DeviceType::DiscreteGpu));
            assert!(matches!(got, Ok("dx12")), "{got:?}");
            assert_eq!(opened, 1);
        }
    }

    #[test]
    fn without_a_dx12_adapter_the_other_backends_are_used() {
        let (got, _) = run(false, missing("dx12"), Ok(DeviceType::DiscreteGpu));
        assert!(matches!(got, Ok("rest")), "{got:?}");
        let (got, _) = run(true, missing("dx12"), Ok(DeviceType::Cpu));
        assert!(matches!(got, Ok("rest")), "{got:?}");
    }

    /// DX12 luôn có WARP trên Windows: adapter phần mềm không được che GPU thật của backend khác.
    #[test]
    fn a_software_dx12_adapter_yields_to_a_gpu_of_another_backend() {
        let (got, _) = run(false, Ok(DeviceType::Cpu), Ok(DeviceType::IntegratedGpu));
        assert!(matches!(got, Ok("rest")), "{got:?}");
    }

    #[test]
    fn a_software_dx12_adapter_is_used_when_nothing_better_exists() {
        for rest in [missing("rest"), Ok(DeviceType::Cpu)] {
            let (got, opened) = run(false, Ok(DeviceType::Cpu), rest);
            assert!(matches!(got, Ok("dx12")), "{got:?}");
            assert_eq!(opened, 2);
        }
    }

    #[test]
    fn a_software_request_accepts_the_software_dx12_adapter_at_once() {
        let (got, opened) = run(true, Ok(DeviceType::Cpu), Ok(DeviceType::Cpu));
        assert!(matches!(got, Ok("dx12")), "{got:?}");
        assert_eq!(opened, 1);
    }

    #[test]
    fn when_every_attempt_fails_the_error_names_each_reason() {
        let surface = Err(Error::Surface("no surface".into()));
        let (got, _) = run(false, missing("no dx12"), surface);
        assert!(
            matches!(&got, Err(Error::NoAdapter(m)) if m.contains("no dx12") && m.contains("no surface")),
            "{got:?}"
        );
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
