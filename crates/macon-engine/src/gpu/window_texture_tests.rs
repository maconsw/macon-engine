//! Kho texture trên đường cửa sổ (`changes/WP-T3.md` mục 4.3), không cần cửa sổ: bộ vẽ dựng bằng `window_gpu` như
//! `Renderer::new`, khung chạy các hàm mà `Renderer::render` gọi, lên texture đại diện cho bề mặt. Việc `render` gọi
//! `Gpu::open_texture_attempt` đúng chỗ kiểm bằng quét nguồn.

use std::sync::Arc;

use super::context::Gpu;
use super::surface::window_gpu;
use super::textures::{Fault, FaultPoint, arm_fault};
use super::unpremultiply::{FORMAT, surface_stand_in};
use crate::display_list::DisplayList;
use crate::geometry::Color;
use crate::graphics::image::DecodedImage;
use crate::graphics::msaa::Msaa;
use crate::graphics::texture::{
    ResourceDamage, StatusChange, TextureFailure, TextureHandle, TextureStatus,
};
use crate::resource::GpuHealth;
use crate::time::Instant;

const SIZE: (u32, u32) = (16, 16);

/// Bộ vẽ của cửa sổ trên adapter phần mềm; `None` (in `SKIPPED`) nếu máy không có, trừ khi `MACON_REQUIRE_GPU`.
fn window() -> Option<Gpu> {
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
    let health = Arc::new(GpuHealth::default());
    let opaque = [wgpu::CompositeAlphaMode::Opaque];
    let window = window_gpu(&adapter, &[FORMAT], &opaque, Msaa::Off, &health);
    Some(window.expect("window renderer").gpu)
}

fn image(side: u32, texel: [u8; 4]) -> DecodedImage {
    DecodedImage::from_rgba8(side, side, texel.repeat((side * side) as usize)).expect("image")
}

/// Vẽ một khung trống tới hết `draw`; người gọi submit hoặc bỏ.
fn draw(gpu: &mut Gpu) {
    let target = surface_stand_in(&gpu.core.device, SIZE);
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    gpu.draw(&view, Color::BLACK, &DisplayList::new(), None, 1.0, SIZE);
}

/// Một lần thử vẽ có submit, theo thứ tự của `Renderer::render`; trả damage đã lấy.
fn frame(gpu: &mut Gpu) -> Vec<ResourceDamage> {
    let damage = gpu.open_texture_attempt();
    draw(gpu);
    gpu.submit_frame(&Instant::now);
    damage
}

fn reports(gpu: &mut Gpu) -> Vec<StatusChange> {
    let until = gpu.textures.report_mark();
    std::iter::from_fn(|| gpu.next_texture_report(until)).collect()
}

/// Revision của các mục damage của `texture`.
fn revisions(damage: &[ResourceDamage], texture: TextureHandle) -> Vec<u64> {
    damage
        .iter()
        .filter(|d| d.texture == texture)
        .map(|d| d.revision)
        .collect()
}

/// T07 (V16, D1, D3), hàng "lần thử vẽ" của P, PU, PE, PV, R, F ở mục 3.3: phân giải trước, lấy damage sau. Lần tạo hay cập
/// nhật hỏng có damage của `Failed` trong **chính** lần thử đó; khung không để báo cáo mất.
#[test]
fn window_attempt_settles_then_takes_damage() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let img = image(2, [1, 2, 3, 255]);
    let failed = TextureStatus::Failed(TextureFailure::Validation);
    // (trạng thái, tạo hỏng, cập nhật sau một khung: `None` không, `Some(hỏng)`, trạng thái và số mục damage sau lần thử)
    let cases = [
        ("P", false, None, TextureStatus::Ready, 1),
        ("PE", true, None, failed, 2),
        ("PU", false, Some(false), TextureStatus::Ready, 1),
        ("PV", false, Some(true), failed, 2),
    ];
    for (name, broken, update, status, entries) in cases {
        if broken {
            arm_fault(FaultPoint::Make, Fault::Validation);
        }
        let texture = gpu.create_texture(&img).expect("accepted");
        if let Some(broken) = update {
            frame(&mut gpu);
            assert_eq!(reports(&mut gpu).len(), 1, "{name}: the creation");
            if broken {
                arm_fault(FaultPoint::ApplyAfterWrite, Fault::Validation);
            }
            gpu.update_texture(texture, (0, 0), &img).expect("accepted");
        }
        let before = gpu.textures.revision(texture).expect("live");
        assert_eq!(gpu.textures.status(texture), Ok(TextureStatus::Pending));
        assert_eq!(gpu.textures.metadata_len(), (1, 1), "{name}");
        let damage = frame(&mut gpu);
        let after = gpu.textures.revision(texture).expect("live");
        assert_eq!(gpu.textures.status(texture), Ok(status), "{name}");
        assert_eq!(gpu.textures.metadata_len(), (0, 0), "{name}");
        assert_eq!(after > before, entries == 2, "{name}: revision");
        let seen = revisions(&damage, texture);
        assert_eq!(seen.len(), entries, "{name}: {damage:?}");
        assert_eq!(seen.last(), Some(&after), "{name}: this frame sees it");
        // R và F: lần thử kế tiếp không đổi gì, và không làm mất báo cáo của lần trước.
        assert_eq!(frame(&mut gpu), [], "{name}: settled");
        assert_eq!(gpu.textures.revision(texture), Ok(after), "{name}");
        assert_eq!(
            reports(&mut gpu),
            [StatusChange {
                texture,
                status,
                revision: after
            }],
            "{name}"
        );
        gpu.destroy_texture(texture).expect("destroy");
        frame(&mut gpu);
    }
}

/// T67 (D3, L3): `Renderer::render` cần cửa sổ thật nên chỗ gọi kiểm bằng quét nguồn: đúng một lời gọi, sau phép kiểm khung ẩn
/// (khung ẩn không chạm kho) và trước mọi việc có thể trả sớm vì mất device.
#[test]
fn window_render_opens_the_texture_attempt_first() {
    let code = super::non_test_lines(include_str!("surface.rs"))
        .iter()
        .map(|line| line.split("//").next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n");
    let after = |from: usize, what: &str| {
        let at = code[from..].find(what);
        from + at.unwrap_or_else(|| panic!("surface.rs: thiếu `{what}` sau vị trí {from}"))
    };
    let render = after(0, "fn render(");
    let hidden = after(render, "FrameAttemptOutcome::SkippedHidden");
    let call = "self.gpu.open_texture_attempt()";
    let open = after(hidden, call);
    let lost = after(render, "lost_message()");
    let resize = after(render, "self.resize(");
    assert!(open < lost && open < resize, "{open} {lost} {resize}");
    assert_eq!(code.matches(call).count(), 1);
}
