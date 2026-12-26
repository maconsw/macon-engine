//! Các kho tài nguyên theo luật của web, giả lập trên bộ vẽ phần mềm.

use super::super::context::Gpu;
use super::super::scope::with_frame_scopes;
use super::super::targets::book::{FramePins, TargetDesc, TargetKind};
use super::super::textures::MAX_PENDING_UPLOAD_BYTES;
use super::super::unpremultiply::{frame_with, rgba_bytes};
use super::super::window_texture_tests::{image, window, window_for};
use super::Emulated;
use crate::display_list::{DisplayList, ViewportPrimitive};
use crate::error::Error;
use crate::geometry::{Color, Point, Rect, Size};
use crate::graphics::quads::{Quad, QuadEdges, QuadGroupHandle};
use crate::graphics::scene3d::{MeshData, MeshHandle};
use crate::resource::ResourceBudget;
use crate::time::Instant;

const TEXEL: [u8; 4] = [1, 2, 3, 255];

fn quads(count: usize) -> Vec<Quad> {
    vec![Quad::new([0.0, 0.0], [1.0, 1.0], Color::BLACK); count]
}

fn group(gpu: &mut Gpu) -> Result<QuadGroupHandle, Error> {
    gpu.create_quads(&quads(100))
}

/// Lưới một tam giác có `vertices` đỉnh: 24 byte mỗi đỉnh, thêm 12 byte chỉ số.
fn mesh_data(vertices: usize) -> MeshData {
    let positions = (0..vertices).map(|i| [i as f32, 0.0, 0.0]).collect();
    MeshData::new(positions, vec![[0.0, 0.0, 1.0]; vertices], vec![0, 1, 2]).unwrap()
}

fn mesh(gpu: &mut Gpu) -> Result<MeshHandle, Error> {
    gpu.create_mesh(&mesh_data(100))
}

/// Đặt trần GPU bằng đúng phần đang giữ.
fn fill(gpu: &mut Gpu) {
    gpu.acct.budget = ResourceBudget::new(gpu.gpu_bytes_held(), u64::MAX);
}

/// Một khung được gửi, rồi GPU báo xong giữa hai sự kiện của trình duyệt.
fn frame_done(gpu: &mut Gpu) {
    let (device, queue) = (gpu.core.device.clone(), gpu.core.queue.clone());
    queue.submit([]);
    gpu.textures.note_submit(&queue);
    gpu.quads.note_submit(&queue);
    gpu.meshes.note_submit(&queue);
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
}

/// Tạo khi ngân sách chỉ đủ sau khi byte chờ về: bị từ chối bằng `Error::Budget` nói phải làm gì, không đổi gì, và được nhận
/// sau một khung.
fn refused_until_a_frame<T>(gpu: &mut Gpu, create: impl Fn(&mut Gpu) -> Result<T, Error>) {
    let held = gpu.gpu_bytes_held();
    match create(gpu).map(|_| ()) {
        Err(Error::Budget(message)) => {
            assert!(message.contains("draw a frame"), "{message}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(gpu.gpu_bytes_held(), held);
    frame_done(gpu);
    assert_eq!(create(gpu).map(|_| ()), Ok(()));
}

#[test]
fn textures_over_the_upload_cap_are_accepted() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let _web = Emulated::start();
    let large = image(4096, TEXEL);
    let first = gpu.create_texture(&large).unwrap();
    assert_eq!(gpu.textures.upload_pending(), MAX_PENDING_UPLOAD_BYTES);
    assert_eq!(gpu.create_texture(&image(1, TEXEL)).map(|_| ()), Ok(()));
    assert_eq!(gpu.update_texture(first, (0, 0), &large), Ok(()));
}

#[test]
fn quads_over_the_upload_cap_are_accepted() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let _web = Emulated::start();
    // 28 byte mỗi hình: một nhóm dưới trần, hai lần ghi thì vượt.
    let half = quads(1_300_000);
    let first = gpu.create_quads(&half).unwrap();
    assert_eq!(gpu.create_quads(&half).map(|_| ()), Ok(()));
    assert_eq!(gpu.update_quads(first, 0, &half), Ok(()));
    assert_eq!(gpu.set_quad_colors(first, 0, &[Color::WHITE]), Ok(()));
}

#[test]
fn meshes_over_the_upload_cap_are_accepted() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let _web = Emulated::start();
    let half = mesh_data(1_500_000);
    gpu.create_mesh(&half).unwrap();
    assert_eq!(gpu.create_mesh(&half).map(|_| ()), Ok(()));
}

#[test]
fn a_store_short_of_its_own_pending_bytes_asks_for_a_frame() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let _web = Emulated::start();

    let old = gpu.create_texture(&image(20, TEXEL)).unwrap();
    fill(&mut gpu);
    gpu.destroy_texture(old).unwrap();
    refused_until_a_frame(&mut gpu, |gpu| gpu.create_texture(&image(20, TEXEL)));

    gpu.acct.budget = ResourceBudget::default();
    let old = group(&mut gpu).unwrap();
    fill(&mut gpu);
    gpu.destroy_quads(old).unwrap();
    refused_until_a_frame(&mut gpu, group);

    gpu.acct.budget = ResourceBudget::default();
    let old = mesh(&mut gpu).unwrap();
    fill(&mut gpu);
    gpu.destroy_mesh(old).unwrap();
    refused_until_a_frame(&mut gpu, mesh);
}

#[test]
fn a_store_short_of_the_pending_bytes_of_another_asks_for_a_frame() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let _web = Emulated::start();
    let old = group(&mut gpu).unwrap();
    fill(&mut gpu);
    gpu.destroy_quads(old).unwrap();
    // 2.412 byte của lưới, dưới 2.800 byte của nhóm.
    refused_until_a_frame(&mut gpu, mesh);
}

/// `buffer` còn dùng được không: wgpu từ chối ghi vào buffer đã `destroy`.
fn buffer_lives(gpu: &Gpu, buffer: &wgpu::Buffer) -> bool {
    let write = || gpu.core.queue.write_buffer(buffer, 0, &[0; 4]);
    with_frame_scopes(&gpu.core.device, write)
        .1
        .validation
        .is_none()
}

/// `texture` còn dùng được không: wgpu từ chối tạo view của texture đã `destroy`.
fn texture_lives(gpu: &Gpu, texture: &wgpu::Texture) -> bool {
    let view = || drop(texture.create_view(&wgpu::TextureViewDescriptor::default()));
    with_frame_scopes(&gpu.core.device, view)
        .1
        .validation
        .is_none()
}

/// Bộ nhớ của mỗi loại tài nguyên sau khi huỷ còn sống không, dù một tay cầm wgpu khác vẫn giữ nó (như đối tượng JS chờ dọn
/// rác): nhóm (ba buffer, kể cả buffer cạnh), lưới (hai buffer), texture, ô của pool.
fn alive_after_destroy(gpu: &mut Gpu) -> [bool; 7] {
    let group = group(gpu).unwrap();
    gpu.set_quad_edges(group, 0, &[QuadEdges::NONE]).unwrap();
    let mesh = mesh(gpu).unwrap();
    let texture = gpu.create_texture(&image(20, TEXEL)).unwrap();
    let mut pins = FramePins::default();
    let device = gpu.core.device.clone();
    let desc = TargetDesc::viewport((8, 8), gpu.targets.output());
    gpu.targets.begin_frame();
    let slot = gpu
        .targets
        .acquire(&device, desc, TargetKind::Viewport, &mut pins)
        .expect("slot");

    let (geometry, colors, edges) = gpu.quads.drawable(group).unwrap().buffers();
    let edges = edges.expect("buffer cạnh").clone();
    let (geometry, colors) = (geometry.clone(), colors.clone());
    let drawn = gpu.meshes.drawable(mesh).unwrap();
    let (vertices, indices) = (drawn.vertices().clone(), drawn.indices().clone());
    let pixels = gpu.textures.gpu_texture(texture).unwrap().clone();
    let target = gpu.targets.view(slot).texture().clone();
    let alive = |gpu: &Gpu| {
        let buffers =
            [&geometry, &colors, &edges, &vertices, &indices].map(|b| buffer_lives(gpu, b));
        let textures = [&pixels, &target].map(|t| texture_lives(gpu, t));
        [
            buffers[0],
            buffers[1],
            buffers[2],
            buffers[3],
            buffers[4],
            textures[0],
            textures[1],
        ]
    };
    assert_eq!(alive(gpu), [true; 7], "trước khi huỷ");

    gpu.destroy_quads(group).unwrap();
    gpu.destroy_mesh(mesh).unwrap();
    gpu.destroy_texture(texture).unwrap();
    gpu.targets.end_frame(Instant::now, pins);
    assert!(gpu.targets.release_idle(&FramePins::EMPTY) > 0);
    alive(gpu)
}

#[test]
fn destroying_a_resource_frees_its_memory_at_once() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let _web = Emulated::start();
    assert_eq!(alive_after_destroy(&mut gpu), [false; 7]);
}

/// Native giữ cách cũ: thả tay cầm là đủ, wgpu trả bộ nhớ khi tay cầm cuối cùng mất và GPU xong.
#[test]
fn native_leaves_freeing_to_the_last_handle() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    assert_eq!(alive_after_destroy(&mut gpu), [true; 7]);
}

/// Huỷ đối tượng của ô pool không đụng khung đang ghi: viewport đổi cỡ và bề mặt đổi cỡ mỗi khung làm pool thả ô liên tục,
/// kể cả giữa khung vì thiếu ngân sách.
#[test]
fn frames_never_use_a_target_that_was_freed() {
    let _gpu = crate::gpu::test_gpu();
    let Some(window) = window_for(wgpu::CompositeAlphaMode::PostMultiplied) else {
        return;
    };
    let (mut gpu, mut post) = (window.gpu, window.post.expect("post-multiplied output"));
    let device = gpu.core.device.clone();
    let _web = Emulated::start();
    for k in 0..12_u32 {
        let size = (64 + k % 3, 64);
        let side = 8.0 + (k % 4) as f32 * 8.0;
        let mut list = DisplayList::new();
        for x in [0.0, 32.0] {
            list.push_viewport(ViewportPrimitive::new(
                Rect::new(Point::new(x, 0.0), Size::new(side, side)),
                Color::WHITE,
                DisplayList::new(),
            ));
        }
        let _ = gpu.open_texture_attempt();
        post.resized(size, &mut gpu.acct);
        // Khung lẻ đủ chỗ cho hai viewport chỉ khi pool thả ô rảnh của khung trước, lúc khung đang mở.
        let cells = 2 * rgba_bytes((side as u32, side as u32));
        gpu.acct.budget = match k % 2 {
            0 => ResourceBudget::default(),
            _ => {
                let kept = gpu.gpu_bytes_held() - gpu.targets.bytes();
                ResourceBudget::new(kept + rgba_bytes(size) + cells + 512, u64::MAX)
            }
        };
        let before = gpu.targets.created();
        let clear = Color::BLACK;
        let (drawn, errors, _) =
            frame_with(&device, &mut gpu, &mut post, size, &list, clear, 1.0, false);
        assert!(drawn.is_some(), "khung {k} bị từ chối");
        assert_eq!(errors, Default::default(), "khung {k}");
        assert_eq!(gpu.targets.created(), before + 2, "khung {k}: hai ô mới");
    }
}
