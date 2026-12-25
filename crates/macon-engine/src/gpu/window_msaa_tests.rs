//! Đường cửa sổ ở `Msaa::X4` (WP-MSAA b7), kiểm không cần cửa sổ thật: home1 và CI không có màn hình, nên mọi test ở
//! đây gọi đúng các hàm mà `Renderer` gọi, trên adapter phần mềm và texture đại diện cho bề mặt.
//!
//! - `window_gpu`: định dạng mà bề mặt chọn là định dạng được hỏi khả năng 4 mẫu (`require_msaa`), là định dạng đích của
//!   bộ vẽ, và số mẫu của cấu hình được đặt.
//! - `settle_frame`: attachment tạo trong một khung có error scope lỗi bị thả, rồi vài khung vẽ 1 mẫu (như offscreen).
//! - Bề mặt `PostMultiplied`: ảnh `X4` so với `Off` theo quy tắc một mã texel của nền trong suốt (6.3), và đích trung gian
//!   không bị từ chối khi chỉ attachment rảnh của khung trước làm thiếu chỗ (3.6, 3.7).
//!
//! - Điểm nối `platform` → `Renderer::new`: quét nguồn `platform/mod.rs` (không mở cửa sổ), đối số số mẫu là
//!   `self.config.msaa`.
//!
//! Không có ở đây (cần cửa sổ thật): `Surface::configure`, `get_current_texture`, `present`, và việc chạy `platform::run`
//! thật với `X4` (xem tay: nợ #116, mục 10 của `changes/WP-MSAA.md`).

use std::sync::Arc;

use super::context::Gpu;
use super::retained::policy::RETRY_AFTER_FRAMES;
use super::scope::with_frame_scopes;
use super::surface::{NO_MSAA_FORMAT, window_gpu};
use super::unpremultiply::{
    FORMAT, PostMultipliedOutput, assert_straight_pixels, frame, frame_with, half_green,
    pass_table, read_rgba, rgba_bytes, software_device, staging_bytes_per_pixel, surface_stand_in,
};
use crate::display_list::{DisplayList, RectPrimitive, ViewportPrimitive};
use crate::error::Error;
use crate::geometry::{Color, Point, Rect, Size};
use crate::graphics::msaa::Msaa;
use crate::memory::MemoryLedger;
use crate::profile::ProfileLevel;
use crate::resource::{GpuHealth, ResourceBudget};
use crate::time::Instant;

/// Adapter phần mềm; `None` (in `SKIPPED`) nếu máy không có, trừ khi `MACON_REQUIRE_GPU`.
fn software_adapter() -> Option<wgpu::Adapter> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        force_fallback_adapter: true,
        ..Default::default()
    })) else {
        assert!(
            std::env::var_os("MACON_REQUIRE_GPU").is_none(),
            "MACON_REQUIRE_GPU set but no software adapter"
        );
        println!("SKIPPED: no software adapter");
        return None;
    };
    Some(adapter)
}

/// Bộ vẽ ở định dạng `FORMAT` với số mẫu `samples`, gắn sổ cái bộ nhớ như cửa sổ (`Renderer::attach_memory`), và pass
/// chia alpha của bề mặt `PostMultiplied` cùng định dạng.
fn post_multiplied_gpu(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    samples: u32,
) -> (Gpu, PostMultipliedOutput) {
    let mut gpu = Gpu::new(device.clone(), queue.clone(), FORMAT).expect("bộ vẽ");
    gpu.set_samples(samples);
    gpu.attach_memory(&MemoryLedger::new()).expect("ledger");
    let post = PostMultipliedOutput::new(device, FORMAT).expect("định dạng có số byte");
    (gpu, post)
}

/// Định dạng không có số byte mỗi pixel (depth/stencil gộp, định dạng nén) là lỗi có tên ở đích trung gian của bề mặt
/// `PostMultiplied`, cùng hàm với mọi target của bộ vẽ (`output_format`, 7.1); trước b7 nó âm thầm thành 4 byte mỗi pixel.
#[test]
fn staging_format_without_a_byte_size_is_a_named_error() {
    use wgpu::TextureFormat::{Bc1RgbaUnormSrgb, Depth24PlusStencil8, Rgba8UnormSrgb, Rgba16Float};
    assert_eq!(staging_bytes_per_pixel(Rgba8UnormSrgb).ok(), Some(4));
    assert_eq!(staging_bytes_per_pixel(Rgba16Float).ok(), Some(8));
    for format in [Depth24PlusStencil8, Bc1RgbaUnormSrgb] {
        let got = staging_bytes_per_pixel(format);
        assert!(
            matches!(&got, Err(Error::Surface(message)) if message.contains(&format!("{format:?}"))),
            "test=staging_format_without_a_byte_size_is_a_named_error định dạng {format:?}: được {got:?}, \
             kỳ vọng Error::Surface nêu tên định dạng"
        );
    }
}

/// Đối số của lời gọi bắt đầu ngay sau `(` mở ở đầu `rest`: tách theo dấu phẩy ở mức ngoài cùng tới `)` khớp, bỏ mọi
/// khoảng trắng và đối số rỗng (dấu phẩy cuối của rustfmt).
fn call_arguments(rest: &str) -> Vec<String> {
    let mut depth = 0_usize;
    let mut args = vec![String::new()];
    for c in rest.chars() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' if depth == 0 => break,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                args.push(String::new());
                continue;
            }
            _ => {}
        }
        if let Some(arg) = args.last_mut() {
            arg.push(c);
        }
    }
    args.iter()
        .map(|a| a.split_whitespace().collect::<String>())
        .filter(|a| !a.is_empty())
        .collect()
}

/// Điểm nối `platform::run` → `Renderer::new` (Codex b7 vòng 1), kiểm bằng quét nguồn vì CI và home1 không mở được cửa
/// sổ: phần mã không test của `platform/mod.rs` (bỏ comment) gọi `Renderer::new` (native) và `Renderer::open` (web) mỗi hàm
/// đúng MỘT lần, đối số số mẫu (thứ ba) là `self.config.msaa`, và `Runner` giữ nguyên `WindowConfig` mà `run` nhận (trường viết tắt `config,`). Không thay
/// cho việc xem tay một cửa sổ thật (nợ #116).
#[test]
fn platform_passes_the_window_msaa_to_the_renderer() {
    let lines = super::non_test_lines(include_str!("../platform/mod.rs"));
    let code = lines
        .iter()
        .map(|line| line.split("//").next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n");
    let what = "test=platform_passes_the_window_msaa_to_the_renderer tệp=platform/mod.rs";
    for call in ["Renderer::new(", "Renderer::open("] {
        let calls: Vec<Vec<String>> = code
            .match_indices(call)
            .map(|(at, _)| call_arguments(&code[at + call.len()..]))
            .collect();
        assert_eq!(
            calls.len(),
            1,
            "{what}: phải gọi `{call}..)` đúng một lần, được {calls:?}"
        );
        assert_eq!(
            calls[0].len(),
            4,
            "{what}: `{call}cửa sổ, cỡ, msaa, nhận card phần mềm)`, được {:?}",
            calls[0]
        );
        assert_eq!(
            calls[0][2], "self.config.msaa",
            "{what}: số mẫu của bộ vẽ cửa sổ phải là `WindowConfig::msaa` của cấu hình, được {:?}",
            calls[0]
        );
    }
    let stored = lines.iter().filter(|line| line.trim() == "config,").count();
    assert_eq!(
        stored, 1,
        "{what}: `Runner` phải giữ nguyên `config` mà `run` nhận (`config,`), thấy {stored} dòng"
    );
}

/// `window_gpu` (đường `Renderer::new`) hỏi khả năng 4 mẫu của CHÍNH định dạng mà bề mặt chọn, không phải định dạng của
/// offscreen (`Rgba8UnormSrgb`), đặt số mẫu của cấu hình, và tạo pass chia alpha khi bề mặt là `PostMultiplied`. Adapter
/// thật nào cũng có 4 mẫu ở các định dạng này, nên ca "không có" dùng móc `NO_MSAA_FORMAT`; `Off` không hỏi gì (móc đặt
/// trên đúng định dạng của bề mặt mà vẫn tạo được).
#[test]
fn window_x4_asks_the_real_surface_format() {
    use wgpu::CompositeAlphaMode::{Opaque, PostMultiplied};
    use wgpu::TextureFormat::{Bgra8UnormSrgb, Rgba8Unorm, Rgba8UnormSrgb, Rgba16Float};
    let _gpu = crate::gpu::test_gpu();
    let Some(adapter) = software_adapter() else {
        return;
    };
    let name = adapter.get_info().name;
    let health = Arc::new(GpuHealth::default());
    // (ca, định dạng của bề mặt, alpha mode, cấu hình, định dạng mà adapter coi như không có 4 mẫu,
    //  kỳ vọng: `Ok((định dạng đích, số mẫu, có pass chia alpha))`, hoặc `Err(định dạng phải nêu trong lỗi)`)
    let cases = [
        (
            "bề mặt sRGB, định dạng offscreen không có 4 mẫu",
            &[Rgba8Unorm, Bgra8UnormSrgb][..],
            Opaque,
            Msaa::X4,
            Some(Rgba8UnormSrgb),
            Ok((Bgra8UnormSrgb, 4, false)),
        ),
        (
            "chính định dạng của bề mặt không có 4 mẫu",
            &[Rgba8Unorm, Bgra8UnormSrgb][..],
            Opaque,
            Msaa::X4,
            Some(Bgra8UnormSrgb),
            Err(Bgra8UnormSrgb),
        ),
        (
            "Off không hỏi khả năng",
            &[Rgba8Unorm, Bgra8UnormSrgb][..],
            Opaque,
            Msaa::Off,
            Some(Bgra8UnormSrgb),
            Ok((Bgra8UnormSrgb, 1, false)),
        ),
        (
            "bề mặt không sRGB, 8 byte mỗi pixel",
            &[Rgba16Float][..],
            Opaque,
            Msaa::X4,
            Some(Rgba8UnormSrgb),
            Ok((Rgba16Float, 4, false)),
        ),
        (
            "bề mặt không sRGB không có 4 mẫu",
            &[Rgba16Float][..],
            Opaque,
            Msaa::X4,
            Some(Rgba16Float),
            Err(Rgba16Float),
        ),
        (
            "bề mặt PostMultiplied",
            &[Bgra8UnormSrgb][..],
            PostMultiplied,
            Msaa::X4,
            None,
            Ok((Bgra8UnormSrgb, 4, true)),
        ),
    ];
    for (case, formats, alpha, msaa, no_msaa, want) in cases {
        NO_MSAA_FORMAT.with(|f| f.set(no_msaa));
        let built = window_gpu(&adapter, formats, &[alpha], msaa, &health);
        NO_MSAA_FORMAT.with(|f| f.set(None));
        // Giữ nguyên biến thể lỗi: API cam kết `Error::Unsupported`, không chỉ một thông điệp.
        let got = built.map(|w| {
            assert_eq!(w.alpha_mode, alpha, "{case}");
            assert_eq!(
                w.gpu.targets.format(),
                w.format,
                "{case}: định dạng đích của bộ vẽ"
            );
            (w.format, w.gpu.msaa.samples(), w.post.is_some())
        });
        match want {
            Ok(want) => assert!(
                matches!(&got, Ok(built) if *built == want),
                "test=window_x4_asks_the_real_surface_format ca={case} msaa={msaa:?}: được {got:?}, kỳ vọng Ok({want:?})"
            ),
            Err(format) => assert!(
                matches!(&got, Err(Error::Unsupported(message))
                    if message.contains("4x MSAA")
                        && message.contains(&format!("{format:?}"))
                        && message.contains(&name)),
                "test=window_x4_asks_the_real_surface_format ca={case} msaa={msaa:?}: được {got:?}, kỳ vọng \
                 Error::Unsupported nêu {format:?} và adapter {name:?}"
            ),
        }
    }
    let empty = window_gpu(&adapter, &[], &[Opaque], Msaa::X4, &health).map(|_| ());
    assert!(
        matches!(empty, Err(Error::Surface(_))),
        "bề mặt không báo định dạng nào: {empty:?}"
    );
}

/// W-6: lỗi GPU thật lúc tạo bộ vẽ là `Err` của `window_gpu`, không chỉ ra stderr. `Rgba32Float` có số byte mỗi pixel nên
/// qua được bước chọn định dạng, nhưng không trộn màu được khi device không xin `FLOAT32_BLENDABLE`: pipeline lỗi.
#[test]
fn a_renderer_that_fails_to_build_is_an_error() {
    let _gpu = crate::gpu::test_gpu();
    let Some(adapter) = software_adapter() else {
        return;
    };
    let health = Arc::new(GpuHealth::default());
    let built = window_gpu(
        &adapter,
        &[wgpu::TextureFormat::Rgba32Float],
        &[wgpu::CompositeAlphaMode::Opaque],
        Msaa::Off,
        &health,
    )
    .map(|_| ());
    assert!(
        matches!(&built, Err(Error::Device(m)) if m.contains("validation")),
        "được {built:?}"
    );
    assert_eq!(health.uncaptured_count(), 0, "lỗi phải nằm trong scope");
}

/// W-13: cửa sổ rộng hơn 8192 pixel (nhiều màn hình ghép) vẽ được nếu adapter cho phép. Chỉ bề mặt được lớn hơn: texture của
/// app và viewport giữ giới hạn 8192 như offscreen, để cùng một cảnh không vẽ khác nhau tuỳ máy.
#[test]
fn a_window_wider_than_8192_pixels_draws_on_a_capable_adapter() {
    let _gpu = crate::gpu::test_gpu();
    let Some(adapter) = software_adapter() else {
        return;
    };
    let max = adapter.limits().max_texture_dimension_2d;
    if max <= 8192 {
        println!("SKIPPED: adapter chỉ có {max}");
        return;
    }
    let health = Arc::new(GpuHealth::default());
    let built = window_gpu(
        &adapter,
        &[FORMAT],
        &[wgpu::CompositeAlphaMode::Opaque],
        Msaa::Off,
        &health,
    );
    let mut gpu = built.expect("bộ vẽ").gpu;
    let device = gpu.core.device.clone();
    assert_eq!(device.limits().max_texture_dimension_2d, max);
    assert_eq!(gpu.textures.max_dimension(), 8192, "texture của app");

    // Rộng chia hết 64: `read_rgba` không cần đệm hàng.
    let size = (8256, 4);
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        Rect::new(Point::new(8252.0, 0.0), Size::new(4.0, 4.0)),
        Color::rgb(1.0, 0.0, 0.0),
    ));
    list.push_viewport(ViewportPrimitive::new(
        Rect::new(Point::default(), Size::new(8193.0, 1.0)),
        Color::WHITE,
        DisplayList::new(),
    ));
    let ((image, skipped), errors) = with_frame_scopes(&device, || {
        let target = surface_stand_in(&device, size);
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        gpu.draw(&view, Color::BLACK, &list, None, 1.0, size);
        gpu.submit_frame(&Instant::now);
        let queue = gpu.core.queue.clone();
        let skipped = gpu.acct.diagnostics.viewports_skipped;
        (read_rgba(&device, &queue, &target), skipped)
    });
    assert_eq!(errors, Default::default());
    assert_eq!(skipped, 1, "viewport rộng hơn 8192 vẫn bị bỏ qua");
    let pixels = image.as_chunks::<4>().0;
    assert_eq!(pixels[0], [0, 0, 0, 255]);
    assert_eq!(pixels[8255], [255, 0, 0, 255], "mép phải của cửa sổ");
}

/// Đường cửa sổ gọi `Gpu::finish_attachments` sau error scope của khung (`surface::settle_frame`, như offscreen): khung vừa
/// TẠO attachment mà scope lỗi thì attachment bị thả ngay, và `RETRY_AFTER_FRAMES` lần thử sau vẽ 1 mẫu thay vì lỗi lại y
/// hệt mỗi khung; sau đó 4 mẫu lại. Mỗi khung là một lần thử (`begin_attempt`/`end_attempt`, như vòng lặp của
/// `platform`). Ảnh của mọi khung không lỗi là alpha thẳng của mô hình.
#[test]
fn a_failed_window_frame_releases_its_new_attachment() {
    let _gpu = crate::gpu::test_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let (mut gpu, mut post) = post_multiplied_gpu(&device, &queue, 4);
    let size = (128, 96);
    gpu.begin_attempt(1, ProfileLevel::Counters);
    let (drawn, errors, _) = frame(&device, &mut gpu, &mut post, size, true);
    gpu.end_attempt();
    assert_eq!(drawn, Some(false));
    assert!(errors.validation.is_some(), "khung 1 phải lỗi: {errors:?}");
    assert_eq!(gpu.drawn_samples, [4], "khung 1 vẽ 4 mẫu, tạo attachment");
    assert!(
        gpu.msaa_targets().is_empty(),
        "attachment tạo trong khung lỗi phải được thả: {:?}",
        gpu.msaa_targets()
    );
    let mut samples = Vec::new();
    for attempt in 2..=u64::from(RETRY_AFTER_FRAMES) + 2 {
        gpu.begin_attempt(attempt, ProfileLevel::Counters);
        let (drawn, errors, target) = frame(&device, &mut gpu, &mut post, size, false);
        gpu.end_attempt();
        assert_eq!((drawn, errors), (Some(false), Default::default()));
        assert_straight_pixels(&device, &queue, &target, "sau khung lỗi");
        samples.extend(gpu.drawn_samples.iter().copied());
    }
    let mut want = vec![1; RETRY_AFTER_FRAMES as usize];
    want.push(4);
    assert_eq!(samples, want, "số mẫu các khung sau khung lỗi");
}

/// Khung hết bộ nhớ lúc tạo attachment (lỗi tiêm): ô tạo trong khung vẫn là mục sống của sổ pool, attachment bị thả sau
/// error scope thì byte của nó chờ GPU xong submit của khung rồi mới về.
#[test]
fn pool_ledger_oom_attempt() {
    use super::frame_fault::{FrameFault, Stage, arm, disarm};
    let _gpu = crate::gpu::test_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let (mut gpu, mut post) = post_multiplied_gpu(&device, &queue, 4);
    gpu.begin_attempt(1, ProfileLevel::Counters);
    arm(Stage::Attachment, FrameFault::OutOfMemory, Arc::default());
    let (_, errors, _) = frame(&device, &mut gpu, &mut post, (128, 96), false);
    let unused = disarm();
    gpu.end_attempt();
    assert!(!unused, "lỗi tiêm không được dùng");
    assert!(
        errors.out_of_memory || errors.validation.is_some(),
        "{errors:?}"
    );
    assert!(gpu.msaa_targets().is_empty());
    let snapshot = gpu.targets.book().ledger().snapshot();
    assert_eq!((snapshot.open_grants, snapshot.reserved), (0, 0));
    assert_eq!(snapshot.held_total, gpu.targets.bytes());
    assert_eq!(snapshot.pending_release, 128 * 96 * 4 * 4);
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU finishes");
    // Lần thả sau submit chưa có callback: khung kế tiếp nhờ GPU báo, rồi lần thử sau nữa rút.
    frame(&device, &mut gpu, &mut post, (128, 96), false);
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU finishes");
    gpu.open_texture_attempt();
    assert_eq!(gpu.targets.book().ledger().pending_release(), 0);
}

/// Hai pixel của bề mặt `PostMultiplied` (alpha thẳng, sau pass chia) có thể đến từ hai texel nhân trước của đích trung
/// gian lệch nhau tối đa một mã mỗi kênh không (quy tắc nền trong suốt của 6.3, như `one_texel_code_apart` của
/// `offscreen/msaa_tests.rs`). Phép chia là bảng `table` của chính pass trên adapter này (`pass_table`), không phải mô
/// hình: kênh RGB của texel `(mã, α)` thành `table[(α · 256 + mã) · 4]`; alpha đi qua nguyên vẹn.
fn one_texel_code_apart(table: &[u8], off: [u8; 4], x4: [u8; 4]) -> bool {
    let straight = |code: u8, alpha: u8| table[(usize::from(alpha) * 256 + usize::from(code)) * 4];
    off[3].abs_diff(x4[3]) <= 1
        && (0..3).all(|c| {
            (0..=255_u8)
                .filter(|&code| straight(code, off[3]) == off[c])
                .any(|code| {
                    (code.saturating_sub(1)..=code.saturating_add(1))
                        .any(|near| straight(near, x4[3]) == x4[c])
                })
        })
}

/// Cảnh có mép phủ một phần và nhiều mức alpha, trên nền trong suốt một phần: hình bo góc ở toạ độ lẻ, hình chồng
/// hình, một hình đục.
fn edges_scene() -> DisplayList {
    let mut list = DisplayList::new();
    for (origin, size, color, radius) in [
        (
            (4.3, 5.7),
            (40.0, 30.0),
            Color::new(0.0, 1.0, 0.0, 0.5),
            7.5,
        ),
        (
            (30.25, 20.5),
            (50.0, 40.0),
            Color::new(0.9, 0.1, 0.2, 0.75),
            12.0,
        ),
        (
            (60.6, 10.4),
            (20.0, 50.0),
            Color::new(0.0, 0.0, 1.0, 1.0),
            3.3,
        ),
    ] {
        list.push_rect(
            RectPrimitive::new(
                Rect::new(Point::new(origin.0, origin.1), Size::new(size.0, size.1)),
                color,
            )
            .rounded(radius),
        );
    }
    list
}

/// Bề mặt `PostMultiplied` ở `X4` (3.6): khung resolve vào đích trung gian (màu nhân trước), pass chia alpha vẫn 1 mẫu,
/// nên ảnh trên bề mặt như `Off`: giống từng byte, hoặc trên adapter khác lệch tối đa một mã ở texel nhân trước
/// (`one_texel_code_apart`). Hai bộ vẽ trên cùng adapter, cùng cảnh có mép và alpha, ở scale 1 và 1,5; bộ vẽ `X4` phải
/// thật sự vẽ 4 mẫu (`drawn_samples`). In số pixel lệch mỗi scale.
#[test]
fn post_multiplied_x4_matches_off() {
    let _gpu = crate::gpu::test_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let (mut off, mut off_post) = post_multiplied_gpu(&device, &queue, 1);
    let (mut x4, mut x4_post) = post_multiplied_gpu(&device, &queue, 4);
    let table = pass_table(&device, &queue, &off_post);
    let size = (128, 96);
    let clear = Color::new(1.0, 0.5, 0.0, 0.4);
    let list = edges_scene();
    for scale in [1.0_f32, 1.5] {
        let mut images = Vec::new();
        for (gpu, post, samples) in [(&mut off, &mut off_post, 1), (&mut x4, &mut x4_post, 4)] {
            let (drawn, errors, target) =
                frame_with(&device, gpu, post, size, &list, clear, scale, false);
            assert_eq!(
                (drawn, errors),
                (Some(false), Default::default()),
                "scale={scale}"
            );
            assert_eq!(gpu.drawn_samples, [samples], "scale={scale}: số mẫu đã vẽ");
            images.push(read_rgba(&device, &queue, &target));
        }
        let (mut differing, mut partial) = (0, 0);
        for (i, (a, b)) in images[0]
            .as_chunks::<4>()
            .0
            .iter()
            .zip(images[1].as_chunks::<4>().0)
            .enumerate()
        {
            let (x, y) = (i % size.0 as usize, i / size.0 as usize);
            partial += usize::from(a[3] != 0 && a[3] != 255);
            if a == b {
                continue;
            }
            differing += 1;
            assert!(
                one_texel_code_apart(&table, *a, *b),
                "test=post_multiplied_x4_matches_off msaa=X4 scale={scale} pixel=({x}, {y}): Off {a:?}, X4 {b:?}: \
                 X4 phải giống Off hoặc lệch tối đa một mã ở texel nhân trước của đích trung gian (6.3, nền trong suốt)"
            );
        }
        assert!(partial > 0, "scale={scale}: cảnh phải có alpha một phần");
        println!(
            "MEASURED msaa post-multiplied scale={scale} pixels={} alpha_partial={partial} differing={differing}",
            images[0].len() / 4
        );
    }
}

/// Đích trung gian của bề mặt `PostMultiplied` (3.6, 3.7): khi tạo nó vượt trần cứng chỉ vì attachment nhiều mẫu RẢNH của
/// khung trước, attachment đó được thả TRƯỚC khi từ chối, rồi đích trung gian được tạo; thiếu dù đã thả thì vẫn từ chối
/// (attachment vẫn đã thả). Texture viewport rảnh là bậc sau: giữ nguyên khi thả attachment là đủ, chỉ nhường khi còn thiếu. Gọi `staging` đúng chỗ
/// `Renderer` gọi: sau `resized` (cấu hình bề mặt cỡ mới), ngoài khung. Byte tính độc lập: attachment `4 mẫu × 4 B ×
/// rộng × cao`, viewport `8 × 8 × 4`.
#[test]
fn staging_releases_idle_msaa_before_refusing() {
    let _gpu = crate::gpu::test_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let (mut gpu, mut post) = post_multiplied_gpu(&device, &queue, 4);
    let (a, b) = ((128, 96), (64, 48));
    let viewport = rgba_bytes((8, 8));
    let attachments = 4 * (rgba_bytes(a) + viewport);
    let red = Color::new(1.0, 0.0, 0.0, 0.5);
    let scene = |size| {
        let mut list = half_green(size);
        list.push_viewport(ViewportPrimitive::new(
            Rect::new(Point::new(0.0, 0.0), Size::new(8.0, 8.0)),
            Color::new(0.0, 0.0, 1.0, 1.0),
            DisplayList::new(),
        ));
        list
    };
    // Khung ở cỡ `a`, ngân sách rộng: viewport và lớp chính vẽ 4 mẫu; sau khung hai attachment và texture viewport rảnh.
    // Trả phần giữ không gồm đích trung gian và attachment (`base`), sau khi bề mặt đổi sang cỡ `b`.
    let first_frame = |gpu: &mut Gpu, post: &mut PostMultipliedOutput| {
        gpu.acct.budget = ResourceBudget::new(u64::MAX, u64::MAX);
        post.resized(a, &mut gpu.acct);
        let (drawn, errors, _) = frame_with(&device, gpu, post, a, &scene(a), red, 1.0, false);
        assert_eq!((drawn, errors), (Some(false), Default::default()));
        assert_eq!(gpu.drawn_samples, [4, 4], "khung cỡ a vẽ 4 mẫu");
        assert_eq!(gpu.msaa_targets().len(), 2, "hai attachment rảnh");
        let held = gpu.gpu_bytes_held();
        post.resized(b, &mut gpu.acct);
        let base = held - rgba_bytes(a) - attachments;
        assert_eq!(
            gpu.gpu_bytes_held(),
            base + attachments,
            "đổi cỡ thả đích trung gian"
        );
        base
    };
    // (ca, ngân sách so với `base + ảnh b`, đích trung gian được tạo)
    for (case, short, created, kept) in [
        ("thiếu 1 byte dù thả hết", viewport + 1, false, 0),
        ("chỉ vừa khi thả viewport", viewport, true, 0),
        ("vừa đúng trần", 0, true, viewport),
    ] {
        let base = first_frame(&mut gpu, &mut post);
        let before = post.created;
        let budget = base + rgba_bytes(b) - short;
        gpu.acct.budget = ResourceBudget::new(budget, u64::MAX);
        let view = post.staging(&mut gpu, b);
        let what = format!("test=staging_releases_idle_msaa_before_refusing msaa=X4 ca={case}");
        assert_eq!(view.is_some(), created, "{what}: đích trung gian");
        assert!(
            gpu.msaa_targets().is_empty(),
            "{what}: attachment rảnh phải được thả: {:?}",
            gpu.msaa_targets()
        );
        assert_eq!(gpu.pool_bytes().1, kept, "{what}: texture viewport rảnh");
        let staging = if created { rgba_bytes(b) } else { 0 };
        assert_eq!(
            (post.held_bytes(), gpu.acct.staging_bytes),
            (staging, staging),
            "{what}: byte đích trung gian"
        );
        assert_eq!(
            post.created,
            before + u64::from(created),
            "{what}: số cấp phát"
        );
        assert!(gpu.gpu_bytes_held() <= budget, "{what}: phần giữ ≤ trần");
    }
    // Khung cỡ `b` trên đích trung gian vừa tạo, thêm chỗ cho instance nhưng không đủ cho attachment cỡ `b`: cả khung 1
    // mẫu, ảnh đúng.
    let base = gpu.gpu_bytes_held() - rgba_bytes(b);
    gpu.acct.budget = ResourceBudget::new(base + rgba_bytes(b) + 4096, u64::MAX);
    let (drawn, errors, target) =
        frame_with(&device, &mut gpu, &mut post, b, &scene(b), red, 1.0, false);
    assert_eq!((drawn, errors), (Some(false), Default::default()));
    assert_eq!(gpu.drawn_samples, [1, 1], "khung cỡ b hạ xuống 1 mẫu");
    assert_eq!(post.created, 5, "đích trung gian cỡ b dùng lại");
    assert_straight_pixels(&device, &queue, &target, "khung cỡ b");
}

/// Đường cửa sổ, `Off` và `X4`: texture viewport rảnh của khung trước nhường chỗ (1) cho đích trung gian của bề mặt
/// `PostMultiplied`, không có nó thì cả khung bị từ chối, và (2) cho hình của khung. Không gì bị bỏ.
#[test]
fn idle_viewports_yield_in_the_window() {
    let _gpu = crate::gpu::test_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let size = (64, 48);
    let place = |x, y, w, h| Rect::new(Point::new(x, y), Size::new(w, h));
    let mut hidden = DisplayList::new();
    hidden.push_viewport(ViewportPrimitive::new(
        place(0.0, 0.0, 32.0, 16.0),
        Color::new(0.0, 0.0, 1.0, 1.0),
        DisplayList::new(),
    ));
    let mut shapes = DisplayList::new();
    for i in 0..60 {
        shapes.push_rect(RectPrimitive::new(
            place((i % 10) as f32 * 6.0, (i / 10) as f32 * 6.0, 4.0, 4.0),
            Color::new(1.0, 0.0, 0.0, 1.0),
        ));
    }
    for samples in [1, 4] {
        let (mut gpu, mut post) = post_multiplied_gpu(&device, &queue, samples);
        let frame = |gpu: &mut Gpu, post: &mut PostMultipliedOutput, list: &DisplayList| {
            let (drawn, errors, _) =
                frame_with(&device, gpu, post, size, list, Color::BLACK, 1.0, false);
            assert_eq!(errors, Default::default(), "{samples} mẫu");
            let d = gpu.stats().diagnostics;
            (drawn, d.over_budget, d.rects_dropped)
        };
        let view = rgba_bytes((32, 16));
        let fixed = gpu.gpu_bytes_held();
        for resized in [true, false] {
            let what = format!("{samples} mẫu, đổi cỡ bề mặt {resized}");
            gpu.acct.budget = ResourceBudget::new(u64::MAX, u64::MAX);
            post.resized(size, &mut gpu.acct);
            assert_eq!(frame(&mut gpu, &mut post, &hidden), (Some(false), 0, 0));
            assert!(gpu.pool_bytes().1 >= view, "{what}: texture viewport rảnh");
            if resized {
                // Bề mặt đổi cỡ thả đích trung gian: khung sau phải xin lại chỗ cho nó.
                post.resized((8, 8), &mut gpu.acct);
            }
            // Vừa khít đích trung gian và 60 hình khi pool rỗng.
            let budget = fixed + rgba_bytes(size) + 60 * crate::resource::BYTES_PER_QUAD as u64;
            gpu.acct.budget = ResourceBudget::new(budget, u64::MAX);
            if resized {
                // Chỉ còn chỗ cho đích trung gian khi texture rảnh đã đi.
                gpu.acct.budget = ResourceBudget::new(fixed + rgba_bytes(size), u64::MAX);
                assert!(post.staging(&mut gpu, size).is_some(), "{what}: bị từ chối");
                assert_eq!(gpu.pool_bytes().1, 0, "{what}");
                gpu.acct.budget = ResourceBudget::new(budget, u64::MAX);
            }
            assert_eq!(
                frame(&mut gpu, &mut post, &shapes),
                (Some(false), 0, 0),
                "{what}: không hình nào bị bỏ"
            );
        }
        // List rỗng không xin thêm gì, nhưng phần giữ vượt trần chỉ vì texture rảnh thì texture vẫn nhường.
        gpu.acct.budget = ResourceBudget::new(u64::MAX, u64::MAX);
        frame(&mut gpu, &mut post, &hidden);
        gpu.acct.budget = ResourceBudget::new(fixed + rgba_bytes(size), u64::MAX);
        frame(&mut gpu, &mut post, &DisplayList::new());
        assert!(
            !gpu.acct.gpu_over_budget(gpu.gpu_bytes_held()),
            "{samples} mẫu: list rỗng"
        );
    }
}
