//! Backend đồ hoạ mà engine xin của wgpu. Biến môi trường `WGPU_BACKEND` chọn backend; các biến `WGPU_*` khác không được
//! đọc.

use crate::error::Error;

/// Cỡ khối bộ nhớ mà wgpu xin của driver rồi chia nhỏ. Bộ cấp phát giữ ít nhất một khối cho mỗi loại bộ nhớ đã dùng tới khi
/// device bị huỷ: mặc định của wgpu (`Performance`) là 128 MiB trên card và 64 MiB mỗi loại ở RAM, dù cảnh chỉ cần vài MiB.
/// `MemoryUsage` bắt đầu ở 8 và 4 MiB, gấp đôi theo số khối chung đang có, tới 64 và 32 MiB.
///
/// Đổi lại, tài nguyên lớn hơn cỡ của khối chung KẾ TIẾP (không phải của khối lớn nhất) được cấp một khối riêng, trả ngay khi
/// nó bị huỷ. Khi mới có một khối chung trên card thì ngưỡng là 16 MiB, nên một đích cỡ cửa sổ đã có thể vượt. Mỗi loại bộ nhớ
/// có số khối, tức có ngưỡng, của riêng nó.
const MEMORY_HINTS: wgpu::MemoryHints = wgpu::MemoryHints::MemoryUsage;

#[cfg(test)]
thread_local! {
    /// Móc test: cỡ khối của các device tạo trên luồng này, thay [`MEMORY_HINTS`].
    pub(crate) static HINTS: std::cell::RefCell<Option<wgpu::MemoryHints>> =
        const { std::cell::RefCell::new(None) };
}

/// Mô tả device của mọi bộ vẽ, cửa sổ lẫn offscreen.
pub(crate) fn device_descriptor(
    required_features: wgpu::Features,
    required_limits: wgpu::Limits,
) -> wgpu::DeviceDescriptor<'static> {
    let memory_hints = MEMORY_HINTS;
    #[cfg(test)]
    let memory_hints = HINTS.with_borrow(Clone::clone).unwrap_or(memory_hints);
    wgpu::DeviceDescriptor {
        required_features,
        required_limits,
        memory_hints,
        ..Default::default()
    }
}

/// Instance wgpu cho mã sản phẩm: các backend của `WGPU_BACKEND`, hoặc mặc định của wgpu khi biến không đặt.
pub(crate) fn wgpu_instance() -> Result<wgpu::Instance, Error> {
    Ok(wgpu::Instance::new(descriptor(wgpu::Backends::from_env())?))
}

/// Cấu hình instance khi `WGPU_BACKEND` cho tập `chosen` (`None`: biến không đặt). Tập rỗng (chuỗi rỗng hoặc không tên nào
/// đúng) là lỗi, không lùi về mặc định: người đặt biến cần biết nó không có tác dụng.
fn descriptor(chosen: Option<wgpu::Backends>) -> Result<wgpu::InstanceDescriptor, Error> {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    if let Some(backends) = chosen {
        if backends.is_empty() {
            return Err(Error::NoAdapter(
                "WGPU_BACKEND names no known backend (use vulkan, dx12, metal or gl)".into(),
            ));
        }
        descriptor.backends = backends;
    }
    Ok(descriptor)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display_list::{DisplayList, RectPrimitive};
    use crate::geometry::{Color, Point, Rect, Size};
    use crate::offscreen::{OffscreenConfig, OffscreenRenderer};
    use wgpu::Backends;

    #[test]
    fn no_choice_keeps_the_default_descriptor() {
        let got = descriptor(None).expect("mặc định");
        let default = wgpu::InstanceDescriptor::new_without_display_handle();
        assert_eq!(format!("{got:?}"), format!("{default:?}"));
    }

    /// Chỉ trường `backends` đổi: tuỳ chọn khác của wgpu giữ mặc định.
    #[test]
    fn a_choice_changes_only_the_backends() {
        for name in ["vulkan", "DX12", "gl, metal", "dx12,không-có"] {
            let chosen = Backends::from_comma_list(name);
            let got = descriptor(Some(chosen)).expect(name);
            let want = wgpu::InstanceDescriptor {
                backends: chosen,
                ..wgpu::InstanceDescriptor::new_without_display_handle()
            };
            assert_eq!(format!("{got:?}"), format!("{want:?}"), "{name}");
        }
    }

    #[test]
    fn a_choice_without_a_known_backend_is_an_error() {
        for name in ["", "không-có", ",", "dx13"] {
            let got = descriptor(Some(Backends::from_comma_list(name)));
            assert!(
                matches!(&got, Err(Error::NoAdapter(m)) if m.contains("WGPU_BACKEND")),
                "{name:?}: {got:?}"
            );
        }
    }

    /// Cỡ khối chỉ đổi số byte xin của driver, không đổi pixel nào.
    #[test]
    fn small_memory_blocks_reserve_less_and_draw_the_same_image() {
        let _watchdog = crate::offscreen::test_watchdog();
        let area = Rect::new(Point::new(4.0, 4.0), Size::new(40.0, 30.0));
        let mut list = DisplayList::new();
        list.push_rect(RectPrimitive::new(area, Color::rgb(0.9, 0.3, 0.1)).rounded(9.0));
        let config = OffscreenConfig::new().with_prefer_software(true);
        let draw = |hints: Option<wgpu::MemoryHints>| {
            HINTS.set(hints);
            let renderer = OffscreenRenderer::new(config);
            HINTS.set(None);
            let mut renderer = match renderer {
                Ok(renderer) => renderer,
                Err(Error::NoAdapter(why)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
                    println!("SKIPPED: {why}");
                    return None;
                }
                Err(e) => panic!("{e}"),
            };
            let size = Size::new(64.0, 48.0);
            let image = renderer
                .render(&list, size, 1.0, Color::BLACK, None)
                .expect("frame");
            Some((image.rgba, renderer.reserved_gpu_bytes()))
        };
        let Some((want, large)) = draw(Some(wgpu::MemoryHints::Performance)) else {
            return;
        };
        let (got, small) = draw(None).expect("adapter");
        assert!(got == want, "ảnh khác");
        // `None`: backend không có bộ cấp phát này. 0: driver không cho chia khối.
        if let Some(large) = large.filter(|&bytes| bytes > 0) {
            let small = small.expect("cùng backend");
            assert!(small * 2 < large, "{small} so với {large}");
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
