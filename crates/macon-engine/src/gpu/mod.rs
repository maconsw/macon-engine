//! Toàn bộ phần GPU của engine (wgpu), chia theo trách nhiệm:
//!
//! - `context`: thiết bị, hàng đợi và trạng thái riêng của một bộ vẽ (`Gpu`); `draw`: dựng và submit một lớp.
//! - `surface`: bề mặt cửa sổ (`Renderer`); `recovery`: phản ứng khi mất khung; `frame`: kết quả một khung;
//!   `unpremultiply`: pass cuối chia alpha cho bề mặt `PostMultiplied`.
//! - `release`: thả device của một GPU đã mất mà không làm sập hay treo tiến trình.
//! - `backend`: backend đồ hoạ xin của wgpu (`WGPU_BACKEND`).
//! - `scope`: error scope đồng bộ (hết bộ nhớ, validation) quanh một khung.
//! - `pipeline`, `batch`, `instance`, `target`, `clip`: pipeline dùng chung, gộp lượt vẽ, mã hoá instance, kích thước đích, vùng clip (scissor).
//!   Clip bo góc (WP-CLIP): `clip::rounded` là số học, luật bỏ hình thừa và bản ghi; `clip::pipelines` là biến thể có
//!   clip của mọi pipeline (`clip.wgsl`).
//! - `paint`: buffer paint của gradient (mã hoá, dedupe trong lớp, trần stop của khung, lý do lùi).
//! - `image` (WP-IMG): đặt quad ảnh, kẹp vùng nguồn, toạ độ texel, instance; pipeline và sampler của ảnh.
//! - `path`: phần CPU của bộ vẽ path (cache lưới, tolerance, cull, ngân sách tessellation của khung, ghi đỉnh và
//!   chỉ số).
//! - `shadow`: bóng giải tích của hình chữ nhật (quy về pixel, điều kiện bỏ, instance của `shadow.wgsl`).
//! - `effect_bounds`: biên cộng dồn của chuỗi hiệu ứng (`effect_chain_bounds`, ADR 0019 QĐ-12), nguồn duy nhất của
//!   lề hiệu ứng: quad bóng của hình và lề `Blur`/`DropShadow` của lớp. `blur_plan` (WP-BLUR bl2, thuần CPU):
//!   σ px, bậc hạ mẫu, nhân Gaussian, tầm theo bậc và `reach`. `effect_plan` (WP-BLUR bl4a, thuần CPU, chưa
//!   nối vào bộ vẽ): chuỗi hiệu dụng, target `T` và thang hạ của một lớp có hiệu ứng; `effect_passes` (bl4): target
//!   trung gian và danh sách pass của nó trong kế hoạch khung. `effect_draw`: ô uniform, pipeline và encode các pass đó
//!   (`effect.wgsl`); chưa khung thật nào lập pass hiệu ứng (chờ bộ vẽ lớp).
//! - `backdrop_plan` (WP-BACKDROP bk3, thuần CPU, chưa nối vào bộ vẽ): vùng thu, hàm đọc gốc, byte, hạng, bảng quyết định
//!   và thang hạ của một lớp có `Backdrop`. `backdrop_pass` (chưa nối vào bộ vẽ): uniform và pipeline của lệnh ghép tầng nền.
//!   `compose` (WP-GLASS gl3, chưa nối vào bộ vẽ): đuôi `ColorMatrix`/`Noise`, lệnh ghép lớp không `Backdrop` và pass
//!   riêng của hai bộ lọc đó (`compose.wgsl`, `effect.wgsl`, hàm chung ở `filter.wgsl`).
//! - `text_render`, `timer`: atlas glyph, đo thời gian GPU đồng bộ (benchmark offscreen); `frame_timer`: vòng
//!   timestamp không chặn của profiler (ADR 0017 QĐ-15).
//! - `textures`: kho texture của ứng dụng (ADR 0013), byte qua sổ của chính kho.
//! - `meshes` (ADR 0020): kho lưới 3D của ứng dụng, byte qua sổ của chính kho;
//!   `scene3d`: pass 3D có depth, vẽ các lưới đó vào target tạm (`scene3d.wgsl`).
//! - `quads` (ADR 0023): kho nhóm tứ giác của ứng dụng và pipeline của chúng (`quads.wgsl`, `quads_edges.wgsl`); lệnh vẽ ở `draw/quads.rs`.
//! - `reclaim`: kho texture và kho nhóm tứ giác lấy lại byte chờ GPU của nhau khi thiếu ngân sách.
//! - `retained`: render target bền vững `R` (ADR 0017 QĐ-9, E-D3): máy trạng thái thuần (`retained::policy`),
//!   texture và cache `macon.scene_target` trong sổ cái bộ nhớ; `admit`: phép nhận chỗ duy nhất của bộ vẽ
//!   (thả `R` trước khi tạo tài nguyên hay bỏ primitive).
//! - `partial` (E-D3b): lượt vẽ của đường P (chỉ vùng hỏng của `R`: xoá rồi vẽ lại các lượt cắt vùng, `clear.wgsl`).
//! - `scene_output` (E-D4): đưa `R` lên đích của khung (chép, hoặc blit `scene_blit.wgsl`) và đường cửa sổ có `R`, sau cờ
//!   nội bộ; `window_scene_tests` (chỉ test): ảnh của nó so từng byte với vẽ thẳng.
//! - `plan`, `targets` (WP-RT1): kế hoạch khung kiểm trên CPU trước khi encode (`FramePlan`, luật K1–K13) và
//!   pool target (`TargetPool`: texture viewport, attachment nhiều mẫu, pipeline ghép) dựng trên sổ thuần CPU `targets::book`.
//! - `samples` (WP-MSAA b4): chọn số mẫu của khung theo ngân sách (nhánh N1–N4, thuần CPU) và thời gian chờ sau khi cấp
//!   attachment lỗi.
//! - `layer_bounds`, `layer_decide` (WP-LAYER b3, thuần CPU): lượt biên nội dung của một lớp (`content_bounds`) và
//!   bảng quyết định D-L (`decide`); bộ vẽ gọi chúng ở `draw::layer` (b4: vẽ lớp một tầng); `layer_plan_tests` (chỉ
//!   test): cây target hậu tố của kế hoạch so với mô hình CPU độc lập và số đo lượt biên.
//! - `retry` (WP-LAYER b9, thuần CPU, chưa nối vào khung): lịch thử lại chất lượng của lớp bị lùi hay hạ (bảng R-L);
//!   `retry::book` (WP-LAYER-POOL pc0): lịch theo từng phần tử (bảng R-E).
//! - `effect_budget` (WP-LAYER b10, thuần CPU, chưa nối vào khung): ngân sách hiệu dụng của target hiệu ứng sau OOM thật
//!   (`B_eff`, ADR 0019 8.2).
//! - `web`: hai luật mà các kho theo khi chạy trên WebGPU của trình duyệt (không chờ GPU, huỷ đối tượng ngay).
//! - `lock`: khoá toàn cục tuần tự hoá vòng đời device (offscreen và test đơn vị tạo device).
//! - `limits_probe` (chỉ test): ĐO-WEBGPU, nhu cầu storage buffer của gradient so với `Limits::default()`.
//! - `msaa_probe_tests` (chỉ test, WP-MSAA b0): dò khả năng 4 mẫu của adapter bằng wgpu thuần (định dạng, vị trí
//!   mẫu, resolve sRGB, scissor), nạp phép dò scissor dùng chung ở `tests/common/scissor_probe.rs`.
//! - `srgb_probe_tests` (chỉ test, issue #384): đo sai số giải mã và làm tròn sRGB của adapter phần mềm.
//! - `damage_tests` (chỉ test): mô hình CPU tham chiếu của damage, đi cùng đường hình học với `draw`.
//! - `format_tests` (chỉ test, WP-MSAA b1): trần cứng với đích 8 byte mỗi pixel (`Rgba16Float`), byte theo
//!   định dạng thật.
//! - `frame_fault` (chỉ test, issue #202): lỗi GPU tiêm vào từng chặng của một lượt vẽ.
//! - `pipeline_tests` (chỉ test, WP-MSAA b2): bảng pipeline theo số mẫu (`PerSamples`) và số pipeline bộ vẽ tạo
//!   ở cấu hình `Off`.
//! - `window_fault_tests` (chỉ test): khung cửa sổ gặp lỗi GPU báo đúng loại và không làm hỏng các khung sau.
//! - `window_msaa_tests` (chỉ test, WP-MSAA b7): đường cửa sổ ở `Msaa::X4` không cần cửa sổ thật: khả năng 4 mẫu
//!   của định dạng bề mặt thật, attachment tạo trong khung lỗi, bề mặt `PostMultiplied` (ảnh so với `Off`, đích trung
//!   gian và attachment rảnh).
//! - `service` (WP-T3 t3e): `ResourceService` cho `Gpu`, để `Context` của cửa sổ gọi được kho texture;
//!   `service_tests` (chỉ test): ma trận trạng thái × lời gọi của hợp đồng.
//! - `window_texture_tests` (chỉ test, WP-T3): kho texture trên đường cửa sổ: đầu lần thử vẽ (phân giải rồi lấy damage).
//!
//! Module riêng tư: bên ngoài chỉ dùng các tên `pub(crate)` re-export ở đây. Phụ thuộc trong module đi một
//! chiều từ `surface`/`draw` xuống các module lá (`instance`, `target`, `recovery`, `pipeline`, `batch`).

mod admit;
mod backdrop_pass;
mod backdrop_plan;
mod backend;
mod batch;
#[cfg(test)]
pub(crate) use batch::{MAPPED_BYTES, ROOT_RECT_ALLOCS};
mod blur_plan;
mod clip;
mod compose;
mod context;
#[cfg(test)]
pub(crate) mod damage_tests;
mod draw;
mod effect_bounds;
mod effect_budget;
mod effect_draw;
mod effect_passes;
mod effect_plan;
#[cfg(test)]
mod format_tests;
mod frame;
#[cfg(test)]
pub(crate) mod frame_fault;
mod frame_timer;
mod glyph_images;
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) mod growth_tests;
mod image;
mod instance;
mod layer_bounds;
mod layer_decide;
#[cfg(test)]
mod layer_plan_tests;
#[cfg(test)]
mod limits_probe;
mod lock;
mod meshes;
#[cfg(test)]
pub(crate) mod msaa_probe_tests;
mod paint;
mod partial;
mod path;
mod pipeline;
#[cfg(test)]
mod pipeline_tests;
mod plan;
#[cfg(test)]
pub(crate) mod pool_harness;
mod quads;
mod reclaim;
mod recovery;
mod release;
mod retained;
mod retry;
mod samples;
mod scene3d;
mod scene_output;
mod scene_reads;
mod scope;
mod service;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod service_tests;
mod shadow;
#[cfg(test)]
mod srgb_probe_tests;
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) mod submit_index_tests;
mod surface;
mod target;
mod targets;
mod text_render;
mod textures;
mod timer;
mod unpremultiply;
mod web;
#[cfg(test)]
mod window_fault_tests;
#[cfg(test)]
mod window_msaa_tests;
#[cfg(test)]
mod window_recovery_tests;
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod window_scene_tests;
#[cfg(test)]
mod window_texture_tests;

pub(crate) use admit::Item as AdmitItem;
#[cfg(test)]
pub(crate) use admit::log as admit_log;
#[cfg(test)]
pub(crate) use admit::probe as admit_probe;
pub(crate) use backend::wgpu_instance;
pub(crate) use context::Gpu;
#[cfg(test)]
pub(crate) use draw::{
    LayerCheck, LayerDenial, PlanFault, SceneCounters, layer_hooks, set_test_blit_tint,
};
pub(crate) use frame::{drawn_outcome, offscreen_result};
#[cfg(test)]
pub(crate) use frame::{
    presented_attempt_outcome, surface_attempt_outcome, surface_failure_outcome,
};
#[cfg(test)]
pub(crate) use layer_decide::Row as LayerRow;
pub(crate) use lock::lock_gpu;
#[cfg(test)]
#[cfg_attr(target_arch = "wasm32", allow(unused_imports))]
pub(crate) use lock::{set_destroy_hook, set_lock_hook, test_gpu, test_watchdog};
#[cfg(test)]
pub(crate) use paint::PaintFallback;
#[cfg(test)]
pub(crate) use partial::{MUTATION as PARTIAL_MUTATION, Mutation as PartialMutation};
pub(crate) use path::FRAME_TESSELLATION_UNITS;
#[cfg(test)]
pub(crate) use path::{
    MAX_CHAIN_RESTARTS, PathCounters, RedrawValve, effective_tolerance, write_mesh,
};
#[cfg(test)]
pub(crate) use plan::{FramePlan, PassWork, TargetRef};
#[cfg(test)]
pub(crate) use scene_reads::tests::{panel, plain_layer};
// Chỉ test của `platform` dùng hai tên này (logic phục hồi nằm trong `Renderer`).
#[cfg(test)]
pub(crate) use recovery::{MAX_FRAME_RETRIES, recovery_after};
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) use release::REFUSE_DROP;
#[cfg(all(test, any(windows, target_os = "linux")))]
pub(crate) use release::STUCK_DRIVER;
pub(crate) use release::{
    Released, abandon_release, lock_gpu_unless_stuck, panic_text, safe_to_drop,
};
#[cfg(test)]
pub(crate) use retained::policy::{
    MUTATION, Mutation, PathCaps, RETRY_AFTER_FRAMES, mutated as retained_mutated,
};
#[cfg(test)]
pub(crate) use retained::{
    SCENE_TARGET_NAME, drop_log as scene_drop_log, select_log as scene_select_log,
    set_reserve_first,
};
pub(crate) use scene_reads::scene_readers;
// Mô hình CPU của bóng: test ngẫu nhiên GPU của `offscreen` dùng làm tham chiếu (số đoạn lớn).
#[cfg(test)]
pub(crate) use shadow::model as shadow_model;
pub(crate) use surface::{Card, CreateError, Renderer, check_card};
pub(crate) use target::checked_target_size;
#[cfg(test)]
pub(crate) use targets::book::{MSAA_SAMPLES, TargetDesc, TargetFormat, TargetUsage};
pub(crate) use targets::require_msaa;
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) use textures::Observed;

/// Phần mã không test của tệp nguồn `source`: cắt ở module test cuối tệp (`#[cfg(test)]` ngay trước `mod tests
/// {`). So theo dòng (đọc được cả tệp CRLF). Dùng cho test quét nguồn (S-1, QĐ-15).
#[cfg(test)]
pub(crate) fn non_test_lines(source: &str) -> Vec<&str> {
    let lines: Vec<&str> = source.lines().collect();
    let end = lines
        .windows(2)
        .position(|w| {
            w[0].trim() == "#[cfg(test)]"
                && w[1].trim_start().starts_with("mod tests")
                && w[1].trim_end().ends_with('{')
        })
        .unwrap_or(lines.len());
    lines[..end].to_vec()
}
#[cfg(test)]
pub(crate) use textures::{Fault, FaultPoint, MAX_PENDING_UPLOAD_BYTES, arm_fault};
