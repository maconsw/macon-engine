//! Kho texture trên đường cửa sổ (`changes/WP-T3.md` mục 4.3), không cần cửa sổ: bộ vẽ dựng bằng `window_gpu` như
//! `Renderer::new`, khung chạy các hàm mà `Renderer::render` gọi, lên texture đại diện cho bề mặt. Việc `render` gọi
//! `Gpu::open_texture_attempt` đúng chỗ kiểm bằng quét nguồn.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::context::Gpu;
use super::surface::{
    WindowGpu, acquire_within_budget, hard_failures_stalled, next_hard_failures, window_gpu,
};
use super::textures::{Fault, FaultPoint, SubmitMarks, arm_fault};
use super::unpremultiply::{FORMAT, frame as post_frame, rgba_bytes, surface_stand_in};
use crate::display_list::DisplayList;
use crate::error::Error;
use crate::geometry::Color;
use crate::graphics::image::DecodedImage;
use crate::graphics::msaa::Msaa;
use crate::graphics::texture::{
    ResourceDamage, StatusChange, TextureFailure, TextureHandle, TextureStatus, Textures,
};
use crate::profile::FrameAttemptOutcome;
use crate::resource::ledger::{NoPins, ResourceLedger};
use crate::resource::table::next_renderer_id;
use crate::resource::{GpuHealth, ResourceBudget};
use crate::runtime::event::RedrawMode;
use crate::runtime::loop_state::{Commands, LoopState, Refusal};
use crate::runtime::resources::TextureTurns;
use crate::time::Instant;

const SIZE: (u32, u32) = (16, 16);

/// Bộ vẽ của cửa sổ trên adapter phần mềm; `None` (in `SKIPPED`) nếu máy không có, trừ khi `MACON_REQUIRE_GPU`.
pub(super) fn window() -> Option<Gpu> {
    window_for(wgpu::CompositeAlphaMode::Opaque).map(|window| window.gpu)
}

/// Như [`window`], cho bề mặt có đúng một alpha mode.
pub(super) fn window_for(alpha: wgpu::CompositeAlphaMode) -> Option<WindowGpu> {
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
    let window = window_gpu(&adapter, &[FORMAT], &[alpha], Msaa::Off, &health);
    Some(window.expect("window renderer"))
}

pub(super) fn image(side: u32, texel: [u8; 4]) -> DecodedImage {
    DecodedImage::from_rgba8(side, side, texel.repeat((side * side) as usize)).expect("image")
}

/// Vẽ một khung trống tới hết `draw`; người gọi submit hoặc bỏ.
fn draw(gpu: &mut Gpu) {
    let target = surface_stand_in(&gpu.core.device, SIZE);
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    gpu.draw(&view, Color::BLACK, &DisplayList::new(), None, 1.0, SIZE);
}

/// Một lần thử vẽ có submit, theo thứ tự của `Renderer::render`; trả damage đã lấy.
pub(super) fn frame(gpu: &mut Gpu) -> Vec<ResourceDamage> {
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

/// Issue #329, kiểm bằng quét nguồn: khung cỡ 0 trả sớm, nên cờ từ chối của khung trước phải được xoá TRƯỚC phép kiểm cỡ; để lại
/// thì vòng lặp hẹn khung theo một lần từ chối đã cũ.
#[test]
fn a_zero_size_render_clears_the_refusal() {
    let code = super::non_test_lines(include_str!("surface.rs")).join("\n");
    let render = &code[code.find("fn render(").expect("render")..];
    let cleared = render.find("self.refused = None;").expect("cleared");
    let hidden = render.find("if !is_drawable(physical)").expect("size");
    assert!(cleared < hidden, "{cleared} {hidden}");
}

/// Kho không GPU dùng đúng phần CPU của [`super::textures::TextureStore`]: sổ, bảng texture và mốc submit.
struct CpuStore {
    ledger: ResourceLedger,
    textures: Textures<Vec<u8>>,
    marks: SubmitMarks,
}

impl CpuStore {
    fn new() -> Self {
        let ledger = ResourceLedger::new(ResourceBudget::new(1 << 20, 1 << 20));
        Self {
            textures: Textures::new(next_renderer_id(), 64, &ledger),
            ledger,
            marks: SubmitMarks::default(),
        }
    }

    /// Texture 2×2 (16 byte), chưa phân giải.
    fn create(&mut self) -> TextureHandle {
        let img = image(2, [1, 2, 3, 255]);
        let made = self
            .textures
            .create(&mut self.ledger, &NoPins, &img, |b| Ok(b.to_vec()));
        self.marks.add_upload(16);
        made.expect("create").texture()
    }

    fn destroy(&mut self, texture: TextureHandle) {
        let mark = self.marks.next();
        let destroyed = self.textures.destroy(&mut self.ledger, texture, mark);
        let released = destroyed.expect("live").release(&mut self.ledger);
        assert!(released.is_ok());
    }

    /// Submit một khung, và GPU xong nó ngay: ô tiến độ có mốc, kho chưa xử lý.
    fn submit_done(&mut self) {
        let mark = self.marks.issue();
        self.marks.cell().fetch_max(mark, Ordering::Release);
    }

    fn drain(&mut self) {
        self.marks.drain(&mut self.ledger);
    }

    /// (byte chờ trả, byte upload chờ)
    fn waiting(&self) -> (u64, u64) {
        (self.ledger.pending_release(), self.marks.upload_total())
    }
}

/// T11 (V24, B1): submit trước lần huỷ mà xong thì chưa trả byte; submit đầu tiên sau lần huỷ mới trả. Nhiều callback, thứ
/// tự nào cũng để lại mốc lớn nhất.
#[test]
fn release_needs_a_submit_after_the_destroy() {
    let mut s = CpuStore::new();
    let (a, b) = (s.create(), s.create());
    s.submit_done();
    s.destroy(a);
    s.drain();
    assert_eq!(s.waiting(), (16, 0), "only the uploads were in that submit");
    let first = s.marks.issue();
    s.destroy(b);
    let second = s.marks.issue();
    let cell = s.marks.cell();
    cell.fetch_max(first, Ordering::Release);
    s.drain();
    assert_eq!(s.waiting(), (16, 0), "b was destroyed after it");
    cell.fetch_max(second, Ordering::Release);
    cell.fetch_max(first, Ordering::Release);
    s.drain();
    assert_eq!(s.waiting(), (0, 0), "a late older callback changes nothing");
    assert_eq!(s.ledger.used(), 0);
}

/// T12 (B1, hàng "GPU xong" của 3.3): GPU xong mà kho chưa xử lý thì không gì đổi: byte, trạng thái, revision, damage.
#[test]
fn completed_bytes_stay_pending_until_drained() {
    let mut s = CpuStore::new();
    let img = image(2, [1, 2, 3, 255]);
    let mut op = || {
        s.textures
            .create(&mut s.ledger, &NoPins, &img, |b| Ok(b.to_vec()))
            .expect("create")
    };
    let (pending, ready, failed, dead) = (op(), op(), op(), op());
    s.textures.resolve(ready, Ok(()));
    s.textures.resolve(failed, Err(TextureFailure::Validation));
    s.textures.resolve(dead, Ok(()));
    s.marks.add_upload(64);
    s.destroy(dead.texture());
    let seen = |s: &CpuStore| {
        let of = |t| (s.textures.status(t), s.textures.revision(t));
        let all = [pending, ready, failed, dead].map(|op| of(op.texture()));
        (all, s.textures.damage_len(), s.ledger.used(), s.waiting())
    };
    let before = seen(&s);
    assert_eq!(before.0[0].0, Ok(TextureStatus::Pending));
    assert!(matches!(before.0[3].0, Err(Error::InvalidHandle(_))));
    assert_eq!(before.3, (16, 64));
    s.submit_done();
    assert_eq!(seen(&s), before, "the GPU finished, nothing was processed");
    s.drain();
    let after = seen(&s);
    assert_eq!((after.0, after.1), (before.0, before.1));
    assert_eq!((after.2, after.3), (before.2 - 16, (0, 0)));
}

/// T13 (B1): callback muộn của device đã mất ghi vào ô không ai đọc; texture huỷ ở thế hệ mới vẫn chờ submit của nó.
#[test]
fn late_progress_of_a_lost_device_is_ignored() {
    let mut s = CpuStore::new();
    let a = s.create();
    s.destroy(a);
    let old = s.marks.cell();
    let mark = s.marks.issue();
    s.marks.device_lost();
    s.ledger.device_lost();
    assert_eq!(s.waiting(), (0, 0), "nothing waits on a lost device");
    // Sinh sau khi mất device: texture của thế hệ cũ thì sổ trả ngay lúc huỷ, không cần tiến độ nào.
    let b = s.create();
    s.destroy(b);
    // Lớn hơn mọi mốc thật: chỉ việc đổi ô ngăn được nó.
    old.fetch_max(mark + 100, Ordering::Release);
    s.drain();
    assert_eq!(s.waiting(), (16, 16));
    s.submit_done();
    s.drain();
    assert_eq!(s.waiting(), (0, 0));
}

/// Issue #315, trên bề mặt `PostMultiplied` vừa lớn lên, ở `OnDemand`: ứng dụng huỷ texture chiếm chỗ rồi xin MỘT khung. Khung đó
/// bị từ chối vì byte còn chờ GPU: không lần từ chối nào được lấy texture của bề mặt (nó không trả lại được cho swapchain),
/// và engine tự hẹn khung sau tới khi vẽ được, ứng dụng không xin thêm.
#[test]
fn an_on_demand_frame_waiting_for_bytes_is_drawn_without_holding_a_surface_image() {
    let _gpu = crate::gpu::test_gpu();
    let Some(window) = window_for(wgpu::CompositeAlphaMode::PostMultiplied) else {
        return;
    };
    let (mut gpu, mut post) = (window.gpu, window.post.expect("post-multiplied output"));
    let device = gpu.core.device.clone();
    let (small, large) = ((16, 16), (128, 128));
    let texture = gpu.create_texture(&image(64, [1, 2, 3, 255]));
    let texture = texture.expect("accepted");
    // Như `Renderer::render`: cấu hình, lấy texture của bề mặt trong ngân sách, rồi vẽ.
    let mut attempt = |gpu: &mut Gpu, size| {
        let _ = gpu.open_texture_attempt();
        post.resized(size, &mut gpu.acct);
        let mut acquired = false;
        let refused = acquire_within_budget(gpu, Some(&mut post), size, || acquired = true).err();
        if refused.is_none() {
            let (drawn, errors, _) = post_frame(&device, gpu, &mut post, size, false);
            assert_eq!((drawn, errors), (Some(false), Default::default()));
        }
        (acquired, refused)
    };
    assert_eq!(attempt(&mut gpu, small), (true, None));
    let without_texture = gpu.gpu_bytes_held() - rgba_bytes(small) - rgba_bytes((64, 64));
    let cap = without_texture + rgba_bytes(large) + 8192;
    gpu.acct.budget = ResourceBudget::new(cap, u64::MAX);
    let refused = attempt(&mut gpu, large);
    assert_eq!(refused, (false, Some(Refusal::ForGood)), "texture alive");
    gpu.destroy_texture(texture).expect("destroy");

    let mut state = LoopState::default();
    let ask = Commands {
        redraw: true,
        ..Commands::default()
    };
    assert!(state.apply(&ask, true, false).request_redraw);
    let start = Instant::now();
    let mut refusals = 0;
    loop {
        let (acquired, refused) = attempt(&mut gpu, large);
        assert_eq!(acquired, refused.is_none(), "{refused:?}");
        let outcome = match refused {
            Some(_) => FrameAttemptOutcome::Failed,
            None => FrameAttemptOutcome::Presented,
        };
        let told = state.frame_refused(refused, outcome, Instant::now());
        assert_eq!(told, refusals == 0 || refused.is_none(), "told once");
        let asked = state.apply(&Commands::default(), true, false);
        assert!(!asked.request_redraw, "nothing else asks for a frame");
        if refused.is_none() {
            break;
        }
        assert_eq!(refused, Some(Refusal::WaitsForGpu));
        refusals += 1;
        assert!(start.elapsed().as_secs() < 10, "refused forever");
        let due = state.held_until().expect("the next frame is scheduled");
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
        assert!(state.take_held_redraw(due), "the frame is lost");
        assert!(state.admit_redraw(true, true));
    }
    assert!(refusals > 0, "the bytes were still pending");
    assert_eq!(state.held_until(), None);
    assert_eq!(gpu.textures.idle_count(), 0, "never waits for the GPU");
}

/// GPU xong mọi việc đã gửi, **ngoài** engine: callback chạy, kho chưa xử lý.
pub(super) fn gpu_done(gpu: &Gpu) {
    let waited = gpu.core.device.poll(wgpu::PollType::wait_indefinitely());
    waited.expect("the GPU finishes");
}

/// (byte của kho, byte chờ trả, byte upload chờ, số lần chờ GPU)
fn store_state(gpu: &Gpu) -> (u64, u64, u64, u64) {
    let store = &gpu.textures;
    let pending = store.ledger().pending_release();
    (
        store.bytes(),
        pending,
        store.upload_pending(),
        store.idle_count(),
    )
}

/// T14 (V5, B2), hàng "lần thử vẽ" của D0, X, D, DG: byte của texture đã huỷ về ở lần thử đầu tiên sau khi GPU xong submit
/// sau lần huỷ, không lần nào chờ GPU.
#[test]
fn window_gpu_returns_texture_bytes_without_waiting() {
    let _gpu = crate::gpu::test_gpu();
    let (Some(mut gpu), Some(mut other)) = (window(), window()) else {
        return;
    };
    let img = image(2, [1, 2, 3, 255]);
    for framed in [false, true] {
        let texture = gpu.create_texture(&img).expect("accepted");
        if framed {
            frame(&mut gpu);
            gpu_done(&gpu);
            let _ = gpu.open_texture_attempt();
            assert_eq!(store_state(&gpu), (16, 0, 0, 0), "live, uploaded");
        }
        gpu.destroy_texture(texture).expect("destroy");
        gpu_done(&gpu);
        frame(&mut gpu);
        let (bytes, pending, ..) = store_state(&gpu);
        assert_eq!((bytes, pending), (16, 16), "no submit after the destroy");
        gpu_done(&gpu);
        let (bytes, pending, ..) = store_state(&gpu);
        assert_eq!((bytes, pending), (16, 16), "finished, not yet processed");
        frame(&mut gpu);
        assert_eq!(store_state(&gpu), (0, 0, 0, 0), "framed: {framed}");
    }
    // Không ai `poll`: chính lần submit của các khung sau chạy callback khi GPU xong (issue #266).
    let texture = gpu.create_texture(&img).expect("accepted");
    gpu.destroy_texture(texture).expect("destroy");
    frame(&mut gpu);
    let start = Instant::now();
    while gpu.textures.bytes() > 0 {
        assert!(start.elapsed().as_secs() < 10, "no submit ever ran it");
        std::thread::sleep(std::time::Duration::from_millis(1));
        frame(&mut gpu);
    }
    assert_eq!(store_state(&gpu), (0, 0, 0, 0));
    // X: tay cầm của bộ vẽ khác không chạm texture trùng số ô ở đây.
    let foreign = other.create_texture(&img).expect("accepted");
    let here = gpu.create_texture(&img).expect("accepted");
    assert!(matches!(
        gpu.destroy_texture(foreign),
        Err(Error::InvalidHandle(_))
    ));
    frame(&mut gpu);
    assert_eq!(gpu.textures.status(here), Ok(TextureStatus::Ready));
    assert_eq!(gpu.textures.bytes(), 16);
}

/// Issue #276: bề mặt `PostMultiplied` lớn lên, đích trung gian không vừa trần vì texture của ứng dụng nên khung bị bỏ
/// trước submit. Ứng dụng huỷ texture để lấy chỗ: byte phải về dù chưa khung nào vẽ được, không chờ GPU, rồi khung vẽ lại
/// được. Không ai `poll` ngoài engine.
#[test]
fn refused_post_multiplied_frames_still_return_destroyed_bytes() {
    let _gpu = crate::gpu::test_gpu();
    let Some(window) = window_for(wgpu::CompositeAlphaMode::PostMultiplied) else {
        return;
    };
    let (mut gpu, mut post) = (window.gpu, window.post.expect("post-multiplied output"));
    let device = gpu.core.device.clone();
    let (small, large) = ((16, 16), (128, 128));
    let mut attempt = |gpu: &mut Gpu, size| {
        let _ = gpu.open_texture_attempt();
        post.resized(size, &mut gpu.acct);
        let (drawn, errors, _) = post_frame(&device, gpu, &mut post, size, false);
        assert_eq!(errors, Default::default());
        drawn.is_some()
    };
    let texture = gpu.create_texture(&image(64, [1, 2, 3, 255]));
    let texture = texture.expect("accepted");
    assert!(attempt(&mut gpu, small), "the small surface fits");
    // Trần đủ cho đích trung gian lớn và cảnh của khung, nhưng không đủ khi còn cả texture (16 KiB).
    let without_texture = gpu.gpu_bytes_held() - rgba_bytes(small) - rgba_bytes((64, 64));
    let cap = without_texture + rgba_bytes(large) + 8192;
    gpu.acct.budget = ResourceBudget::new(cap, u64::MAX);
    assert!(!attempt(&mut gpu, large), "the texture takes the room");
    gpu.destroy_texture(texture).expect("destroy");
    assert!(!attempt(&mut gpu, large), "the bytes are still pending");
    let start = Instant::now();
    while !attempt(&mut gpu, large) {
        assert!(
            start.elapsed().as_secs() < 10,
            "refused forever: {:?}",
            store_state(&gpu)
        );
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let (bytes, pending, _, waits) = store_state(&gpu);
    assert_eq!(
        (bytes, pending, waits),
        (0, 0, 0),
        "returned without waiting"
    );
}

/// Issue #281: vẽ `Continuous` trên bề mặt `PostMultiplied` vừa lớn lên, khung đầu bị từ chối vì texture của ứng dụng. Ứng
/// dụng huỷ texture sau một khung bị từ chối mà vòng lặp chưa dừng thì chuỗi khung phải vẽ lại được. Huỷ sau khung thứ hai
/// thì khung thứ ba (giới hạn lỗi liên tiếp) chắc chắn còn chờ GPU trả byte: chờ không phải lỗi cứng. Không huỷ thì vẫn dừng
/// đúng ở giới hạn: không vẽ lặp mãi. Vòng lặp chạy đúng `LoopState` và phép đếm lỗi của `Renderer::render`.
#[test]
fn a_continuous_loop_survives_a_refused_post_multiplied_frame() {
    const FRAMES: u32 = 10;
    let _gpu = crate::gpu::test_gpu();
    for destroy_after in [Some(0), Some(1), None] {
        let Some(window) = window_for(wgpu::CompositeAlphaMode::PostMultiplied) else {
            return;
        };
        let (mut gpu, mut post) = (window.gpu, window.post.expect("post-multiplied output"));
        let device = gpu.core.device.clone();
        let mut attempt = |gpu: &mut Gpu, size| {
            let _ = gpu.open_texture_attempt();
            post.resized(size, &mut gpu.acct);
            let (drawn, errors, _) = post_frame(&device, gpu, &mut post, size, false);
            assert_eq!(errors, Default::default());
            let fits = drawn.is_some();
            let for_good = !fits && post.refusal(gpu, size) == Refusal::ForGood;
            (fits, for_good)
        };
        let (small, large) = ((16, 16), (128, 128));
        let texture = gpu.create_texture(&image(64, [1, 2, 3, 255]));
        let texture = texture.expect("accepted");
        assert!(attempt(&mut gpu, small).0, "the small surface fits");
        // Như `refused_post_multiplied_frames_still_return_destroyed_bytes`: chỉ thiếu chỗ khi còn texture.
        let without_texture = gpu.gpu_bytes_held() - rgba_bytes(small) - rgba_bytes((64, 64));
        let cap = without_texture + rgba_bytes(large) + 8192;
        gpu.acct.budget = ResourceBudget::new(cap, u64::MAX);

        let mut state = LoopState::default();
        let start = Commands {
            mode: Some(RedrawMode::Continuous),
            ..Commands::default()
        };
        let mut pending = state.apply(&start, true, false).request_redraw;
        let (mut hard, mut drawn) = (0, Vec::new());
        while pending && drawn.len() < FRAMES as usize {
            let (fits, for_good) = attempt(&mut gpu, large);
            hard = next_hard_failures(hard, for_good);
            state.set_surface_stalled(hard_failures_stalled(hard));
            pending = state
                .apply(&Commands::default(), true, false)
                .request_redraw;
            if destroy_after == Some(drawn.len()) {
                gpu.destroy_texture(texture).expect("destroy");
            }
            drawn.push(fits);
            // Nhịp vsync của cửa sổ thật; GPU kịp xong submit rỗng, không ai `poll`.
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(!drawn[0], "the texture takes the room");
        let limit = super::MAX_FRAME_RETRIES as usize;
        if let Some(after) = destroy_after {
            assert_eq!(drawn.len(), FRAMES as usize, "the loop stopped: {drawn:?}");
            // Khung ngay sau lần huỷ gửi mốc, khung kế tiếp nhận byte.
            assert!(!drawn[after + 1], "still pending: {drawn:?}");
            assert!(drawn[after + 2..].iter().all(|fits| *fits), "{drawn:?}");
        } else {
            assert_eq!(drawn, vec![false; limit], "refused for good");
        }
        assert_eq!(gpu.textures.idle_count(), 0, "never waits for the GPU");
    }
}

/// T15 (V14, B2), bốn hàng `create` BD, BG, BS, BSG: rút tiến độ trước; chỉ chờ GPU khi vẫn thiếu **và** byte chờ đủ bù.
/// "GPU chưa xong" dựng bằng lần huỷ chưa có submit nào sau nó: không phụ thuộc tốc độ GPU.
#[test]
fn create_polls_before_it_waits() {
    let _gpu = crate::gpu::test_gpu();
    let img = image(2, [1, 2, 3, 255]);
    // (tên, texture còn vừa ngân sách, GPU đã xong, nhận, byte sau lời gọi, byte chờ trả, số lần chờ)
    let cases = [
        ("BD", 3, false, true, 48, 0, 1),
        ("BG", 3, true, true, 48, 0, 0),
        ("BS", 2, false, false, 48, 16, 0),
        ("BSG", 2, true, false, 32, 0, 0),
    ];
    for (name, room, done, accepted, bytes, pending, waits) in cases {
        let Some(mut gpu) = window() else { return };
        let first = gpu.create_texture(&img).expect("accepted");
        for _ in 0..2 {
            gpu.create_texture(&img).expect("accepted");
        }
        frame(&mut gpu);
        gpu_done(&gpu);
        gpu.destroy_texture(first).expect("destroy");
        if done {
            frame(&mut gpu);
            gpu_done(&gpu);
        }
        assert_eq!(gpu.textures.ledger().pending_release(), 16, "{name}");
        let budget = ResourceBudget::new(room * 16, 1 << 20);
        let (device, queue) = (&gpu.core.device, &gpu.core.queue);
        let made = gpu.textures.create(device, queue, budget, &img);
        match &made {
            Ok(_) => assert!(accepted, "{name}"),
            Err(e) => assert!(!accepted && matches!(e, Error::Budget(_)), "{name}: {e:?}"),
        }
        let state = store_state(&gpu);
        assert_eq!(
            (state.0, state.1, state.3),
            (bytes, pending, waits),
            "{name}"
        );
    }
}

/// B1, L3: device mất mà chưa ai biết, rồi `poll` của lời gọi thiếu chỗ là chỗ đầu tiên thấy. wgpu gọi callback mất device
/// rồi panic (Vulkan); kho phải ghi nhận mất device chứ không sập. Panic khi device còn sống thì không bị nuốt. Đầu lần thử
/// vẽ và lượt phát không `poll` (W-7, issue #266): lỗi đã tiêm vẫn còn nguyên sau chúng.
#[test]
fn device_loss_found_by_the_progress_poll_is_noted() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let img = image(2, [1, 2, 3, 255]);
    let texture = gpu.create_texture(&img).expect("accepted");
    arm_fault(FaultPoint::Poll, Fault::Panic);
    let _ = gpu.open_texture_attempt();
    gpu.open_turn();
    assert!(gpu.textures.upload_pending() > 0, "a poll would have run");
    let alive = catch_unwind(AssertUnwindSafe(|| {
        gpu.textures.poll_progress(&gpu.core.device);
    }));
    assert!(alive.is_err(), "not a device loss: it must propagate");
    frame(&mut gpu);
    gpu.destroy_texture(texture).expect("destroy");
    let pending = gpu.create_texture(&img).expect("accepted");
    gpu_done(&gpu);
    gpu.core.device.destroy();
    assert!(!gpu.textures.device_lost(), "nobody knows yet");
    arm_fault(FaultPoint::Poll, Fault::Panic);
    gpu.textures.poll_progress(&gpu.core.device);
    gpu.settle_textures();
    assert!(gpu.textures.device_lost());
    assert_eq!(store_state(&gpu), (16, 0, 0, 0), "nothing waits any more");
    let changes = reports(&mut gpu);
    let lost = TextureStatus::Failed(TextureFailure::DeviceLost);
    assert_eq!(changes.len(), 1);
    assert_eq!((changes[0].texture, changes[0].status), (pending, lost));
}

/// L3: `create` thiếu ngân sách rút tiến độ, và chính lần rút thấy device đã mất: lỗi là mất device, không phải `Budget`.
#[test]
fn create_reports_a_device_loss_found_while_draining() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let img = image(2, [1, 2, 3, 255]);
    gpu.create_texture(&img).expect("accepted");
    gpu_done(&gpu);
    gpu.core.device.destroy();
    assert!(!gpu.textures.device_lost(), "nobody knows yet");
    let (device, queue) = (&gpu.core.device, &gpu.core.queue);
    let full = ResourceBudget::new(16, 1 << 20);
    let made = gpu.textures.create(device, queue, full, &img);
    assert!(matches!(made, Err(Error::DeviceLost(_))), "{made:?}");
    assert_eq!(gpu.textures.upload_pending(), 0, "the loss is noted");
}

/// T25 (L1, L3, B1): mọi hàng của bảng 3.3 ở L, LP, LD và hàng "mất device" của mọi trạng thái, trên đường cửa sổ. Mỗi ô:
/// (kết quả, revision, damage, byte sống, byte chờ, đã ghi nhận); trạng thái sau đó luôn là `Err(DeviceLost)`.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn device_loss_is_noted_only_by_the_listed_calls() {
    type Cell = (&'static str, Option<i64>, i64, i64, i64, bool);
    let _gpu = crate::gpu::test_gpu();
    let img = image(2, [1, 2, 3, 255]);
    let kind = |result: Result<(), Error>| match result {
        Ok(()) => "Ok",
        Err(Error::DeviceLost(_)) => "DeviceLost",
        Err(Error::InvalidHandle(_)) => "InvalidHandle",
        Err(other) => panic!("{other:?}"),
    };
    let failed = TextureStatus::Failed(TextureFailure::DeviceLost);
    let flush = |gpu: &mut Gpu| gpu.textures.flush().unwrap_or_default();
    // Dựng trạng thái như `contract.py`, chưa mất device.
    let setup = |gpu: &mut Gpu, state: &str| {
        if state == "F" {
            arm_fault(FaultPoint::Make, Fault::Validation);
        }
        let texture = gpu.create_texture(&img).expect("accepted");
        if !["P", "D0"].contains(&state) {
            assert_eq!(flush(gpu).len(), 1);
            frame(gpu);
        }
        if state == "PU" {
            gpu.update_texture(texture, (0, 0), &img).expect("accepted");
        }
        if ["D0", "D", "DG"].contains(&state) {
            gpu.destroy_texture(texture).expect("live");
        }
        if state == "DG" {
            frame(gpu);
            gpu_done(gpu);
        }
        texture
    };
    let lost = "DeviceLost";
    let ops = [
        "create",
        "create_blocking",
        "update",
        "update_blocking",
        "destroy",
        "read",
        "frame",
        "gpu_done",
    ];
    for op in ops {
        let refused = ("DeviceLost", Some(0), 0, 0, 0, true);
        // L, LP, LD.
        let cells: [Cell; 3] = match op {
            "destroy" => [
                ("Ok", None, 1, -16, 0, true),
                ("Ok", None, -1, -16, 0, true),
                ("InvalidHandle", None, 0, 0, 0, false),
            ],
            "read" => [
                (lost, Some(0), 0, 0, 0, false),
                (lost, Some(0), 0, 0, 0, false),
                (lost, None, 0, 0, 0, false),
            ],
            "frame" => [
                ("Ok", Some(0), 0, 0, 0, true),
                ("Ok", Some(1), -1, 0, 0, true),
                ("Ok", None, -1, 0, -16, true),
            ],
            "gpu_done" => [
                ("Ok", Some(0), 0, 0, 0, false),
                ("Ok", Some(0), 0, 0, 0, false),
                ("Ok", None, 0, 0, 0, false),
            ],
            _ => [refused, refused, (lost, None, 0, 0, -16, true)],
        };
        for ((name, state), want) in [("L", "R"), ("LP", "P"), ("LD", "D")]
            .into_iter()
            .zip(cells)
        {
            let Some(mut gpu) = window() else { return };
            let texture = setup(&mut gpu, state);
            gpu.textures.simulate_device_lost();
            let before = gpu.textures.observe(texture);
            let result = match op {
                "create" => gpu.create_texture(&img).map(drop),
                "create_blocking" => gpu.create_texture_blocking(&img).map(drop),
                "update" => gpu.update_texture(texture, (0, 0), &img),
                "update_blocking" => gpu.update_texture_blocking(texture, (0, 0), &img),
                "destroy" => gpu.destroy_texture(texture),
                "read" => {
                    let info = gpu.texture_info(texture);
                    assert!(matches!(info, Err(Error::DeviceLost(_))));
                    gpu.textures.status(texture).map(drop)
                }
                "frame" => {
                    let _ = gpu.open_texture_attempt();
                    Ok(())
                }
                _ => {
                    gpu_done(&gpu);
                    Ok(())
                }
            };
            let (revision, damage, live, pending, noted, waits) =
                gpu.textures.observe(texture).since(before);
            let got = (kind(result), revision, damage, live, pending, noted);
            assert_eq!((got, waits), (want, 0), "{name} x {op}");
            let status = gpu.textures.status(texture);
            assert_eq!(kind(status.map(drop)), lost, "{name} x {op}");
            let reported = name == "LP" && op != "destroy";
            let events = if reported {
                vec![(texture, failed)]
            } else {
                vec![]
            };
            assert_eq!(flush(&mut gpu), events, "{name} x {op}");
        }
    }
    // Chính lúc mất device: engine chưa biết gì, chỉ hàm đọc đổi câu trả lời.
    for state in ["P", "PU", "R", "F", "D0", "D", "DG", "X"] {
        let (Some(mut gpu), Some(mut other)) = (window(), window()) else {
            return;
        };
        let here = setup(&mut gpu, if state == "X" { "R" } else { state });
        let texture = if state == "X" {
            other.create_texture(&img).expect("accepted")
        } else {
            here
        };
        let before = gpu.textures.observe(texture);
        gpu.textures.simulate_device_lost();
        let change = gpu.textures.observe(texture).since(before);
        let revision = ["P", "PU", "R", "F"].contains(&state).then_some(0);
        assert_eq!(change, (revision, 0, 0, 0, false, 0), "{state}");
        let status = gpu.textures.status(texture);
        assert_eq!(kind(status.map(drop)), lost, "{state}");
        let events = if ["P", "PU"].contains(&state) {
            vec![(texture, failed)]
        } else {
            vec![]
        };
        assert_eq!(flush(&mut gpu), events, "{state}");
    }
}

/// L3, issue #250: device mất **giữa** lời gọi (ở bước cuối còn có thể lỗi, hay trong lúc chờ GPU, chỗ wgpu panic) thì chính lời
/// gọi đó trả `DeviceLost` và ghi nhận: byte chờ về 0 ngay, không đợi lời gọi sau.
#[test]
fn device_loss_inside_a_call_is_noted_by_that_call() {
    let _gpu = crate::gpu::test_gpu();
    let img = image(2, [1, 2, 3, 255]);
    for op in ["create", "update", "wait"] {
        let Some(mut gpu) = window() else { return };
        let kept = gpu.create_texture(&img).expect("accepted");
        let gone = gpu.create_texture(&img).expect("accepted");
        gpu.destroy_texture(gone).expect("live");
        assert_eq!(gpu.textures.ledger().pending_release(), 16);
        let result = if op == "wait" {
            gpu.core.device.destroy();
            assert!(!gpu.textures.device_lost(), "nobody knows yet");
            arm_fault(FaultPoint::Poll, Fault::Panic);
            gpu.reclaim_textures().map(drop)
        } else {
            arm_fault(FaultPoint::Prepare, Fault::DeviceLost);
            if op == "create" {
                gpu.create_texture(&img).map(drop)
            } else {
                gpu.update_texture(kept, (0, 0), &img)
            }
        };
        assert!(
            matches!(result, Err(Error::DeviceLost(_))),
            "{op}: {result:?}"
        );
        assert_eq!(store_state(&gpu), (16, 0, 0, 0), "{op}: noted");
    }
}

/// T17 (V24, B1, U1): lần thử vẽ bị bỏ trước submit không cấp mốc: byte chờ hai loại ở nguyên dù GPU rảnh.
#[test]
fn dropped_attempt_keeps_texture_bytes_waiting() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let img = image(2, [1, 2, 3, 255]);
    let texture = gpu.create_texture(&img).expect("accepted");
    gpu.create_texture(&img).expect("accepted");
    gpu.destroy_texture(texture).expect("destroy");
    let (_, _, uploads, _) = store_state(&gpu);
    assert!(uploads > 0);
    let _ = gpu.open_texture_attempt();
    draw(&mut gpu);
    gpu.discard_frame(&Instant::now);
    gpu_done(&gpu);
    gpu.textures.drain_progress();
    assert_eq!(store_state(&gpu), (32, 16, uploads, 0), "nothing submitted");
    frame(&mut gpu);
    gpu_done(&gpu);
    gpu.textures.drain_progress();
    assert_eq!(store_state(&gpu), (16, 0, 0, 0));
}

/// Ba trường texture của `ResourceStats`, sau khi kiểm S1, S2 của `changes/WP-T4.md`: hai số byte không chồng nhau, cộng
/// lại đúng bằng byte của kho và nằm trong `gpu_bytes_held`.
pub(super) fn texture_fields(gpu: &Gpu, context: &str) -> (u64, u64, u64) {
    let stats = gpu.stats();
    let sum = stats.texture_bytes + stats.pending_release_bytes;
    assert_eq!(sum, gpu.textures.bytes(), "{context}: the store's bytes");
    assert!(
        sum <= stats.gpu_bytes_held,
        "{context}: part of gpu_bytes_held"
    );
    (
        stats.textures,
        stats.texture_bytes,
        stats.pending_release_bytes,
    )
}

/// T60 (ADR 0013 QĐ-11), phần cần đường nội bộ: đọc không rút tiến độ, nên byte của texture đã huỷ còn ở
/// `pending_release_bytes` tới khi engine xử lý việc GPU xong, dù GPU đã xong. Lần thử vẽ bị bỏ không trả gì.
#[test]
fn texture_fields_match_the_internal_rows() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    assert_eq!(texture_fields(&gpu, "empty"), (0, 0, 0));
    let first = gpu
        .create_texture(&image(2, [1, 2, 3, 255]))
        .expect("accepted");
    gpu.create_texture(&image(4, [1, 2, 3, 255]))
        .expect("accepted");
    assert_eq!(texture_fields(&gpu, "pending"), (2, 80, 0));
    frame(&mut gpu);
    assert_eq!(texture_fields(&gpu, "ready"), (2, 80, 0));
    gpu.destroy_texture(first).expect("live");
    assert_eq!(texture_fields(&gpu, "destroyed"), (1, 64, 16));
    let _ = gpu.open_texture_attempt();
    draw(&mut gpu);
    gpu.discard_frame(&Instant::now);
    gpu_done(&gpu);
    gpu.textures.drain_progress();
    assert_eq!(texture_fields(&gpu, "frame dropped"), (1, 64, 16));
    frame(&mut gpu);
    gpu_done(&gpu);
    for _ in 0..2 {
        assert_eq!(texture_fields(&gpu, "GPU done, not drained"), (1, 64, 16));
    }
    gpu.textures.drain_progress();
    assert_eq!(texture_fields(&gpu, "drained"), (1, 64, 0));
}

/// T60: texture `Failed` vẫn đếm, với byte của nó, tới khi huỷ; mất device: đọc không đổi số nào, huỷ thì byte về ngay.
#[test]
fn texture_fields_count_failed_textures_and_survive_device_loss() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let img = image(2, [1, 2, 3, 255]);
    arm_fault(FaultPoint::Make, Fault::OutOfMemory);
    let broken = gpu.create_texture(&img).expect("accepted");
    let kept = gpu.create_texture(&img).expect("accepted");
    frame(&mut gpu);
    assert_eq!(
        gpu.textures.status(broken),
        Ok(TextureStatus::Failed(TextureFailure::OutOfMemory))
    );
    assert_eq!(texture_fields(&gpu, "one failed"), (2, 32, 0));
    gpu.destroy_texture(broken).expect("live");
    assert_eq!(texture_fields(&gpu, "failed one destroyed"), (1, 16, 16));
    gpu.textures.simulate_device_lost();
    assert_eq!(
        texture_fields(&gpu, "lost, not noted by a read"),
        (1, 16, 16)
    );
    gpu.destroy_texture(kept).expect("works after device loss");
    assert_eq!(texture_fields(&gpu, "all destroyed"), (0, 0, 0));
}

/// T18 (V13, U1): submit có trước lần ghi mà xong thì chỉ trả byte của các lần ghi trước nó.
#[test]
fn older_submit_does_not_return_newer_uploads() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let texture = gpu
        .create_texture(&image(4, [1, 2, 3, 255]))
        .expect("accepted");
    let (_, _, older, _) = store_state(&gpu);
    frame(&mut gpu);
    let dot = image(1, [9, 9, 9, 255]);
    gpu.update_texture(texture, (0, 0), &dot).expect("accepted");
    let (_, _, both, _) = store_state(&gpu);
    let newer = both - older;
    assert!(newer > 0 && newer < older);
    gpu_done(&gpu);
    gpu.textures.drain_progress();
    assert_eq!(gpu.textures.upload_pending(), newer);
    frame(&mut gpu);
    gpu_done(&gpu);
    gpu.textures.drain_progress();
    assert_eq!(store_state(&gpu), (64, 0, 0, 0));
}

/// T19 (V13, U2): cửa sổ chỉ cập nhật, không huỷ gì, GPU theo kịp: không lần ghi nào chờ GPU dù tổng đã ghi vượt trần.
#[test]
fn window_uploads_without_a_destroy_never_wait() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let img = image(1024, [1, 2, 3, 255]);
    let texture = gpu.create_texture(&img).expect("accepted");
    let one = gpu.textures.upload_pending();
    let writes = 2 * super::textures::MAX_PENDING_UPLOAD_BYTES / one + 1;
    for write in 0..writes {
        frame(&mut gpu);
        gpu_done(&gpu);
        gpu.update_texture(texture, (0, 0), &img).expect("accepted");
        let (_, _, uploads, waits) = store_state(&gpu);
        // Lần ghi của khung trước đã xong nhưng chưa có lần thử vẽ nào rút nó.
        assert!(uploads <= 2 * one && waits == 0, "write {write}: {uploads}");
    }
    // Khung không rút tiến độ (GPU xong, chưa có lần thử mới) thì chính lần ghi rút: vẫn không chờ.
    // Qua `write_texture`: lần nạp qua vòng (`uploads.rs`) tự submit, nên GPU có thể báo xong ngay trong vòng lặp này.
    gpu.textures.uploads.off = true;
    gpu.textures.uploads.clear();
    let fill = super::textures::MAX_PENDING_UPLOAD_BYTES / one;
    for _ in 1..fill {
        gpu.update_texture(texture, (0, 0), &img).expect("accepted");
        let _ = gpu.open_texture_attempt();
    }
    assert_eq!(gpu.textures.upload_pending(), fill * one, "at the cap");
    draw(&mut gpu);
    gpu.submit_frame(&Instant::now);
    gpu_done(&gpu);
    gpu.update_texture(texture, (0, 0), &img).expect("accepted");
    let (_, _, uploads, waits) = store_state(&gpu);
    assert_eq!((uploads, waits), (one, 0));
}

/// T16, số đo P6 của `changes/WP-T3.md` (không phải cổng CI): một lần rút tiến độ khi có byte chờ cả hai loại. Ngưỡng: p95 ≤ 50 µs.
/// `cargo test --release -p macon-engine --lib texture_progress_poll_timing -- --ignored --nocapture`.
#[test]
#[ignore = "đo, chạy tay (release)"]
fn texture_progress_poll_timing() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let img = image(2, [1, 2, 3, 255]);
    let mut us = Vec::new();
    for _ in 0..2_000 {
        let texture = gpu.create_texture(&img).expect("accepted");
        gpu.destroy_texture(texture).expect("destroy");
        frame(&mut gpu);
        let start = std::time::Instant::now();
        gpu.textures.poll_progress(&gpu.core.device);
        us.push(start.elapsed().as_secs_f64() * 1e6);
        gpu_done(&gpu);
        gpu.textures.drain_progress();
        assert_eq!(store_state(&gpu), (0, 0, 0, 0));
    }
    us.sort_by(f64::total_cmp);
    let at = |q: f64| us[((us.len() - 1) as f64 * q) as usize];
    println!(
        "texture_progress: p50 {:.2} us, p95 {:.2} us, max {:.2} us; P6 (p95 <= 50): {}",
        at(0.5),
        at(0.95),
        at(1.0),
        if at(0.95) <= 50.0 { "met" } else { "NOT MET" }
    );
}
