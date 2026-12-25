//! Vẽ offscreen lâu ở trạng thái ổn định thì không gì của engine lớn dần (issue #283). Cảnh, phép đếm và giới hạn của phép
//! đếm: `gpu/growth_tests.rs`.

use super::{OffscreenConfig, OffscreenRenderer};
use crate::error::Error;
use crate::geometry::{Color, Size};
use crate::gpu::growth_tests::{
    FRAMES, SIZE, WINDOW, assert_flat, census, pixels, scenes, text_system,
};
use crate::graphics::msaa::Msaa;
use crate::profile::ProfileLevel;

/// `render` công khai, với target bền vững, `X4` và timer GPU; mỗi khung ghi một texture và tạo rồi huỷ một texture khác.
#[test]
fn a_long_steady_image_run_keeps_nothing() {
    let _watchdog = crate::gpu::test_watchdog();
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_retained_target(true)
        .with_msaa(Msaa::X4)
        .with_profile_level(ProfileLevel::GpuTimings);
    let mut renderer = match OffscreenRenderer::new(config) {
        Ok(renderer) => renderer,
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            println!("SKIPPED: {e}");
            return;
        }
        Err(e) => panic!("{e}"),
    };
    let mut text = text_system();
    let texture = renderer.create_texture(&pixels(0)).expect("texture");
    let lists = scenes(texture);
    let size = Size::new(SIZE.0 as f32, SIZE.1 as f32);

    let mut samples = Vec::new();
    for frame in 1..=FRAMES {
        let level = (frame % 8) as u8;
        renderer
            .update_texture(texture, (0, 0), &pixels(level))
            .expect("update");
        let brief = renderer.create_texture(&pixels(level)).expect("texture");
        renderer.destroy_texture(brief).expect("destroy");
        renderer
            .render(
                &lists[(frame % lists.len() as u64) as usize],
                size,
                1.0,
                Color::BLACK,
                Some(&mut text),
            )
            .expect("render");
        if frame.is_multiple_of(WINDOW) {
            let _gpu = crate::gpu::lock_gpu();
            samples.push(census(&mut renderer.gpu));
        }
    }
    let _held = crate::gpu::lock_gpu();
    assert_flat("offscreen", &mut renderer.gpu, &samples);
}
