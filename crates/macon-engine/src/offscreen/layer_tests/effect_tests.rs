//! `Blur` của lớp trên GPU (WP-BLUR bl5, `changes/WP-BLUR.md` 3.4–3.7, 5): khoảng 8 bit (G-B2), bất biến dịch và clip, số
//! pass, ô uniform của nhiều lớp, chia khối.
//!
//! Oracle của G-B2 là `graphics::blur_ref` (viết từ văn bản kế hoạch, không gọi mã `gpu/`): nội dung mép nguyên màu đục nên
//! target nội dung là đúng mã đã cho, chạy bảng P-B với khoảng [`MODEL`] mỗi lần ghi và đọc, ghép lên nền đục. Nền đục cho alpha 255
//! nên mã đọc về là mã của target, so thẳng, không nới.

use super::*;
use crate::gpu::effect_hooks;
use crate::graphics::blur_ref::{self as br, Bounds, StepPx, Store};
use crate::graphics::effect::{Blur, DropShadow, Effect};

/// Cặp màu nội dung / nền (6.1).
const RED_WHITE: ([u8; 3], [u8; 3]) = ([220, 40, 40], [255; 3]);
const BLACK_WHITE: ([u8; 3], [u8; 3]) = ([0; 3], [255; 3]);
const WHITE_BLACK: ([u8; 3], [u8; 3]) = ([255; 3], [0; 3]);
/// σ của cổng (6.1), px ở scale 1.
const SIGMAS: [f32; 7] = [1.0, 4.0, 8.0, 12.0, 24.0, 48.0, 128.0];

/// Mô hình 8 bit của cổng: sai số ghi và đọc `*Srgb` của adapter, `adapter_srgb_error_within_model` canh hai hằng.
/// Kế hoạch (6.1) chỉ có `ε_q = 0,4` khi ghi và coi phép đọc là chính xác: sai trên llvmpipe. CHỜ PM DUYỆT.
const MODEL: Store = Store::Adapter {
    eps: br::STORE_EPS,
    load: br::LOAD_EPS,
};

/// Khoảng của ảnh nội dung `w x h`: hình `r` màu đục `c`, như pass đầu đọc được.
fn content_bounds(w: usize, h: usize, r: [usize; 4], c: [u8; 3]) -> Bounds {
    let image = |upper| br::rect_image(w, h, r, br::read_color(opaque(c), upper, br::LOAD_EPS));
    Bounds {
        lo: image(false),
        hi: image(true),
    }
}

/// Đưa móc khối uniform về mặc định khi test kết thúc.
struct Chunks;

impl Chunks {
    fn of(slots: u32) -> Self {
        effect_hooks::set_slots_per_chunk(Some(slots));
        Self
    }
}

impl Drop for Chunks {
    fn drop(&mut self) {
        effect_hooks::set_slots_per_chunk(None);
    }
}

fn opaque(c: [u8; 3]) -> Code {
    [c[0], c[1], c[2], 255]
}

fn blurred(content: DisplayList, sigmas: &[f32]) -> LayerPrimitive {
    layer(content, 1.0)
        .with_effects(sigmas.iter().map(|&s| Effect::from(Blur::new(s))))
        .expect("chuỗi hợp lệ")
}

/// Lớp mờ chứa một hình chữ nhật đặc.
fn blurred_rect(r: Rect, c: [u8; 3], sigmas: &[f32]) -> LayerPrimitive {
    blurred(list_of(&[solid(r, color(c))]), sigmas)
}

fn scene(layers: impl IntoIterator<Item = LayerPrimitive>) -> DisplayList {
    let mut list = DisplayList::new();
    for layer in layers {
        list.push_layer(layer);
    }
    list
}

/// Bước và bậc `d_σ` của chuỗi `Blur` ở scale 1.
fn steps(sigmas: &[f32]) -> Vec<(StepPx, u32)> {
    sigmas
        .iter()
        .map(|&s| {
            let step = StepPx::Blur {
                sigma: f64::from(s),
            };
            (step, step.full_level())
        })
        .collect()
}

/// [`check_rect`] với hình vuông 64 px.
fn check_gpu(rig: &mut Rig, pair: ([u8; 3], [u8; 3]), sigmas: &[f32]) {
    check_rect(rig, pair, sigmas, [64, 64]);
}

/// G-B2 một cảnh: hình `rw x rh` px đặt ở (16, 16) trong đích 96 px, σ tính bằng px. In độ lệch mã lớn nhất so lý tưởng (ĐO-B3) và số
/// pixel ngoài khoảng của mô hình trong kế hoạch.
fn check_rect(rig: &mut Rig, (fg, bg): ([u8; 3], [u8; 3]), sigmas: &[f32], [rw, rh]: [usize; 2]) {
    let what = format!("{fg:?} trên {bg:?}, {rw} x {rh}, σ {sigmas:?}");
    // σ dp kẹp ở 64: σ px lớn hơn vẽ ở scale 2.
    let scale = if sigmas.iter().any(|s| *s > 64.0) {
        2.0
    } else {
        1.0
    };
    let dp: Vec<f32> = sigmas.iter().map(|s| s / scale).collect();
    let (near, side) = (16.0 / scale, 96.0 / scale);
    let far = [rw, rh].map(|len| near + len as f32 / scale);
    let list = scene([blurred_rect(rect(near, near, far[0], far[1]), fg, &dp)]);
    let (image, work) = rig.draw(&list, (side, side), scale, color(bg));
    let chain = steps(sigmas);
    let passes: u32 = chain.iter().map(|(s, d)| s.passes(*d)).sum();
    let counts = rig.r.gpu.layer_counts;
    assert_eq!((counts.layers, counts.fallbacks), (1, 0), "{what}");
    assert_eq!(counts.effect_passes, passes, "{what}: effect_passes");
    assert_eq!(work.passes, 2 + passes, "{what}: passes");
    assert_eq!(work.effects_degraded, 0, "{what}");
    let t = only_record(&what).target.expect("T");
    let (w, h) = ((t.x1 - t.x0) as usize, (t.y1 - t.y0) as usize);
    let (x, y) = ((16 - t.x0) as usize, (16 - t.y0) as usize);
    let square = [x, y, x + rw, y + rh];
    let content = br::rect_image(w, h, square, lr::load(opaque(fg)));
    let interval = |content: &Bounds, store| {
        let run = br::run(content, None, &chain, store).expect("mô hình");
        assert_eq!(run.passes, passes, "{what}: mô hình");
        br::composite(opaque(bg), &run.image, 1.0, store).expect("ghép")
    };
    let model = interval(&content_bounds(w, h, square, fg), MODEL);
    let planned = interval(
        &Bounds::exact(content.clone()),
        Store::Quantize { eps: lr::EPS_Q },
    );
    let ideal_steps: Vec<StepPx> = chain.iter().map(|(s, _)| *s).collect();
    let ideal = (sigmas.iter().all(|s| *s <= 4.0)).then(|| {
        let image = br::ideal(&content, None, &ideal_steps).expect("lý tưởng");
        br::composite(opaque(bg), &Bounds::exact(image), 1.0, Store::Exact).expect("ghép")
    });
    let (mut bad, mut worst, mut beyond) = (Vec::new(), 0, 0);
    for py in 0..96u32 {
        for px in 0..96u32 {
            let got = image.pixel(px, py);
            let i = (i64::from(py) - t.y0) as usize * w + (i64::from(px) - t.x0) as usize;
            let inside = contains(t, px, py);
            let (lo, hi) = if inside {
                (model.lo[i], model.hi[i])
            } else {
                (opaque(bg), opaque(bg))
            };
            if (0..4).any(|c| got[c] < lo[c] || got[c] > hi[c]) {
                bad.push((px, py, got, lo, hi));
            }
            beyond += usize::from(
                inside && (0..4).any(|c| got[c] < planned.lo[i][c] || got[c] > planned.hi[i][c]),
            );
            if let Some(ideal) = ideal.as_ref().filter(|_| inside) {
                worst = (0..4).fold(worst, |m, c| m.max(got[c].abs_diff(ideal.lo[i][c])));
            }
        }
    }
    println!(
        "MEASURED blur gpu {what}: T {w} x {h}, lệch lý tưởng {worst} (tính: {}), ngoài khoảng kế hoạch {beyond} px",
        ideal.is_some()
    );
    assert!(
        bad.is_empty(),
        "{what}: {} pixel ngoài khoảng (G-B2), đầu: {:?}",
        bad.len(),
        &bad[..bad.len().min(4)]
    );
}

fn check_all(pair: ([u8; 3], [u8; 3])) {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    for sigma in SIGMAS {
        check_gpu(&mut rig, pair, &[sigma]);
    }
}

#[test]
fn blur_gpu_in_interval_red_on_white() {
    check_all(RED_WHITE);
}

#[test]
fn blur_gpu_in_interval_black_on_white() {
    check_all(BLACK_WHITE);
}

#[test]
fn blur_gpu_in_interval_white_on_black() {
    check_all(WHITE_BLACK);
}

/// Cạnh phải và dưới lệch lưới hạ mẫu (gốc neo là góc trên-trái), nên trung bình hộp khác mẫu điểm (PB-3).
#[test]
fn blur_gpu_in_interval_odd_edges() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    for sigma in [12.0, 24.0, 48.0] {
        for pair in [BLACK_WHITE, WHITE_BLACK] {
            check_rect(&mut rig, pair, &[sigma], [61, 53]);
        }
    }
}

/// Số pass (3.5): 2 ở `d = 1`, 4 ở `d > 1`, cộng dồn theo bước; ảnh của chuỗi cũng trong khoảng.
#[test]
fn blur_passes_counted() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    for (sigmas, passes) in [
        (&[2.0][..], 2),
        (&[12.0], 4),
        (&[2.0, 12.0], 6),
        (&[12.0, 14.0, 3.0], 10),
    ] {
        check_gpu(&mut rig, WHITE_BLACK, sigmas);
        assert_eq!(rig.r.gpu.layer_counts.effect_passes, passes, "{sigmas:?}");
    }
}

/// C-B18: σ dưới 0,25 px như không có bước (làm phẳng, không pass); ở đúng ngưỡng, ảnh lệch tối đa 1 mã.
#[test]
fn blur_identity_threshold_jump() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let r = rect(16.0, 16.0, 48.0, 48.0);
    for (fg, bg) in [BLACK_WHITE, WHITE_BLACK] {
        let size = (64.0, 64.0);
        let (plain, _) = rig.draw(&list_of(&[solid(r, color(fg))]), size, 1.0, color(bg));
        let (below, _) = rig.draw(
            &scene([blurred_rect(r, fg, &[0.2499])]),
            size,
            1.0,
            color(bg),
        );
        let counts = rig.r.gpu.layer_counts;
        assert_eq!((counts.flattened, counts.effect_passes), (1, 0));
        same(&below, &plain, "dưới ngưỡng");
        let (at, _) = rig.draw(&scene([blurred_rect(r, fg, &[0.25])]), size, 1.0, color(bg));
        assert_eq!(rig.r.gpu.layer_counts.effect_passes, 2);
        let worst = at
            .rgba
            .iter()
            .zip(&plain.rgba)
            .map(|(a, b)| a.abs_diff(*b))
            .max();
        assert!(worst <= Some(1), "bước nhảy {worst:?}");
    }
}

/// I-B8: dịch nội dung nguyên pixel thì ảnh dịch đúng bấy nhiêu, từng byte, ở mọi bậc.
#[test]
fn blur_translation_invariant_integer() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let side = 128u32;
    let size = (side as f32, side as f32);
    for sigma in [3.0, 12.0, 24.0, 48.0] {
        let mut at = |dx: f32, dy: f32| {
            let r = rect(40.0 + dx, 44.0 + dy, 71.0 + dx, 77.0 + dy);
            let list = scene([blurred_rect(r, WHITE_BLACK.0, &[sigma])]);
            let (image, _) = rig.draw(&list, size, 1.0, color(WHITE_BLACK.1));
            assert!(rig.r.gpu.layer_counts.effect_passes > 0, "σ {sigma}");
            image
        };
        let base = at(0.0, 0.0);
        for (dx, dy) in [(1u32, 0u32), (5, 3), (13, 8)] {
            let moved = at(dx as f32, dy as f32);
            for y in 0..side - dy {
                for x in 0..side - dx {
                    assert_eq!(
                        base.pixel(x, y),
                        moved.pixel(x + dx, y + dy),
                        "σ {sigma} dịch ({dx}, {dy}) tại ({x}, {y})"
                    );
                }
            }
        }
    }
}

/// I-B5: clip tổ tiên không đổi pixel nào trong clip, kể cả khi nội dung nằm hẳn ngoài clip hay ngoài đích.
#[test]
fn blur_clip_cut_matches_unclipped() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (128.0, 128.0);
    let (fg, bg) = WHITE_BLACK;
    for sigma in [4.0, 12.0, 30.0] {
        for r in [rect(37.0, 41.0, 90.0, 83.0), rect(-30.0, 10.0, 5.0, 60.0)] {
            let content = || scene([blurred_rect(r, fg, &[sigma])]);
            let (whole, _) = rig.draw(&content(), size, 1.0, color(bg));
            assert!(rig.r.gpu.layer_counts.effect_passes > 0, "σ {sigma} {r:?}");
            for clip in [[50, 50, 70, 99], [6, 3, 33, 40], [91, 0, 128, 128]] {
                let [x0, y0, x1, y1] = clip;
                let mut list = DisplayList::new();
                let area = rect(x0 as f32, y0 as f32, x1 as f32, y1 as f32);
                list.push_clip(clipped(area, content()));
                let (cut, _) = rig.draw(&list, size, 1.0, color(bg));
                for y in 0..128 {
                    for x in 0..128 {
                        let inside = (x0..x1).contains(&x) && (y0..y1).contains(&y);
                        let want = if inside {
                            whole.pixel(x, y)
                        } else {
                            opaque(bg)
                        };
                        assert_eq!(cut.pixel(x, y), want, "σ {sigma} {r:?} {clip:?} ({x}, {y})");
                    }
                }
            }
        }
    }
}

/// X13 (phần ảnh): ở scale 5 σ px kẹp 256, nên hai σ dp trên trần cho cùng ảnh; σ dưới trần cho ảnh khác.
#[test]
fn blur_large_sigma_scale5_clamped() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let mut draw = |sigma: f32| {
        let list = scene([blurred_rect(
            rect(4.0, 4.0, 20.0, 20.0),
            WHITE_BLACK.0,
            &[sigma],
        )]);
        let (image, _) = rig.draw(&list, (24.0, 24.0), 5.0, color(WHITE_BLACK.1));
        assert_eq!(rig.r.gpu.layer_counts.effect_passes, 4, "σ {sigma}");
        image
    };
    let clamped = draw(52.0);
    same(&draw(64.0), &clamped, "trên trần");
    assert!(draw(30.0).rgba != clamped.rgba, "dưới trần");
}

/// Bốn ô, mỗi ô một lớp σ khác nhau trong clip riêng.
fn cells(only: Option<usize>) -> DisplayList {
    let mut list = DisplayList::new();
    for (i, sigma) in [2.0f32, 6.0, 12.0, 40.0].into_iter().enumerate() {
        if only.is_none_or(|k| k == i) {
            let x = i as f32 * 48.0;
            let content =
                blurred_rect(rect(x + 9.0, 11.0, x + 38.0, 40.0), WHITE_BLACK.0, &[sigma]);
            list.push_clip(clipped(rect(x, 0.0, x + 48.0, 48.0), scene([content])));
        }
    }
    list
}

/// I-B13 trên GPU: bốn lớp σ khác nhau trong một khung, mỗi lớp bằng từng byte ảnh của nó vẽ một mình; khối uniform 3 ô
/// cho cùng ảnh.
#[test]
fn effect_uniform_slots_multi_layer() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (192.0, 48.0);
    let bg = color(WHITE_BLACK.1);
    let (all, _) = rig.draw(&cells(None), size, 1.0, bg);
    assert_eq!(rig.r.gpu.layer_counts.effect_passes, 2 + 2 + 4 + 4);
    for i in 0..4 {
        let (one, _) = rig.draw(&cells(Some(i)), size, 1.0, bg);
        for y in 0..48 {
            for x in 48 * i as u32..48 * (i as u32 + 1) {
                assert_eq!(all.pixel(x, y), one.pixel(x, y), "ô {i} ({x}, {y})");
            }
        }
    }
    let _chunks = Chunks::of(3);
    let (split, _) = rig.draw(&cells(None), size, 1.0, bg);
    same(&split, &all, "khối 3 ô");
}

/// 3.9: lùi cả lớp đếm `1 + n`, ảnh như lớp không hiệu ứng bị lùi.
#[test]
fn fallback_layer_with_blur_counts_one_plus_n() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let r = rect(16.0, 16.0, 48.0, 48.0);
    let size = (64.0, 64.0);
    let bg = color(WHITE_BLACK.1);
    let (plain, _) = rig.draw(&list_of(&[solid(r, color(WHITE_BLACK.0))]), size, 1.0, bg);
    for check in [LayerCheck::Pre, LayerCheck::Final] {
        layer_hooks::set_deny(Some(Deny {
            check,
            cause: LayerDenial::Demand,
            select: Select::All,
        }));
        let list = scene([blurred_rect(r, WHITE_BLACK.0, &[4.0, 12.0])]);
        let (image, work) = rig.draw(&list, size, 1.0, bg);
        let counts = rig.r.gpu.layer_counts;
        assert_eq!((counts.fallbacks, counts.effect_passes), (1, 0));
        assert_eq!(work.effects_skipped, 3, "{check:?}");
        same(&image, &plain, "lùi cả lớp");
    }
}

/// Cỡ `EffectParams` của shader đúng bằng cửa sổ uniform: pipeline hợp lệ với 624 byte, bị từ chối với 608.
#[test]
fn effect_uniform_size_matches_wgsl() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(rig) = Rig::new() else {
        return;
    };
    let device = &rig.r.gpu.core.device;
    assert!(effect_hooks::accepts_params_size(device, 624));
    assert!(!effect_hooks::accepts_params_size(device, 608));
}

/// Hai hằng của [`MODEL`] đúng trên adapter đang chạy: ghi 1.024 giá trị giữa mỗi cặp mã vào target `*Srgb`, và đọc cả 256
/// mã, đối chiếu với công thức sRGB `f64`.
#[test]
fn adapter_srgb_error_within_model() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(rig) = Rig::new() else {
        return;
    };
    let device = &rig.r.gpu.core.device;
    let queue = &rig.r.gpu.core.queue;
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl("@group(0) @binding(0) var s: texture_2d<f32>;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> { let c = vec2(f32((i << 1u) & 2u), f32(i & 2u)); return vec4(c * 2.0 - 1.0, 0.0, 1.0); }
@fragment fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> { return textureLoad(s, vec2<i32>(p.xy), 0); }".into()),
    });
    let run = |src_format: wgpu::TextureFormat,
               bytes: &[u8],
               bpp: u32,
               h: u32,
               dst_format: wgpu::TextureFormat,
               dst_bpp: u32|
     -> Vec<u8> {
        let size = wgpu::Extent3d {
            width: 256,
            height: h,
            depth_or_array_layers: 1,
        };
        let tex = |format, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let src = tex(
            src_format,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let dst = tex(
            dst_format,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &src,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256 * bpp),
                rows_per_image: Some(h),
            },
            size,
        );
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&bgl)],
            ..Default::default()
        });
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: dst_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let view = src.create_view(&Default::default());
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            }],
        });
        let buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(256 * dst_bpp * h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = device.create_command_encoder(&Default::default());
        let dv = dst.create_view(&Default::default());
        {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &dv,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            p.set_pipeline(&pipe);
            p.set_bind_group(0, &bg, &[]);
            p.draw(0..3, 0..1);
        }
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &dst,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(256 * dst_bpp),
                    rows_per_image: Some(h),
                },
            },
            size,
        );
        queue.submit([enc.finish()]);
        buf.slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        buf.slice(..).get_mapped_range().expect("range").to_vec()
    };
    let (srgb, float) = (
        wgpu::TextureFormat::Rgba8UnormSrgb,
        wgpu::TextureFormat::Rgba32Float,
    );
    let rows = 1024u32;
    let pre = |c: u32, y: u32| (f64::from(c) + (f64::from(y) + 0.5) / f64::from(rows)).min(255.0);
    let mut values = Vec::new();
    for y in 0..rows {
        for c in 0..256 {
            let v = lr::decode(pre(c, y) / 255.0) as f32;
            for word in [v, v, v, (pre(c, y) / 255.0) as f32] {
                values.extend_from_slice(&word.to_le_bytes());
            }
        }
    }
    let stored = run(float, &values, 16, rows, srgb, 4);
    let mut store = [0.0f64; 4];
    for y in 0..rows {
        for c in 0..256 {
            for (ch, worst) in store.iter_mut().enumerate() {
                let got = f64::from(stored[((y * 256 + c) * 4) as usize + ch]);
                *worst = worst.max((got - pre(c, y)).abs() - 0.5);
            }
        }
    }
    let codes: Vec<u8> = (0..=255u8).flat_map(|c| [c; 4]).collect();
    let read = run(srgb, &codes, 4, 1, float, 16);
    let mut load = [0.0f64; 4];
    for c in 0..256usize {
        for (ch, worst) in load.iter_mut().enumerate() {
            let at = c * 16 + ch * 4;
            let v = f64::from(f32::from_le_bytes(
                read[at..at + 4].try_into().expect("4 byte"),
            ));
            let code = if ch == 3 { v } else { lr::encode(v) } * 255.0;
            let error = (code - c as f64).abs();
            if c == 0 || c == 255 {
                assert!(error < 1e-3, "mã {c} kênh {ch} đọc lệch {error}");
            }
            *worst = worst.max(error);
        }
    }
    println!("MEASURED sRGB adapter: ghi {store:?}, đọc {load:?} (mã, ngoài 0,5 của làm tròn)");
    assert!(store.iter().all(|e| *e < br::STORE_EPS), "ghi {store:?}");
    assert!(load[..3].iter().all(|e| *e < br::LOAD_EPS), "đọc {load:?}");
    assert!(load[3] < 1e-3, "đọc alpha {load:?}");
}

/// Bóng của test bl6: offset (px), σ (px), màu sRGB 8 bit và alpha.
#[derive(Clone, Copy, Debug)]
enum Fx {
    Blur(f32),
    Shadow([f32; 2], f32, [u8; 3], f32),
}

impl Fx {
    fn effect(self) -> Effect {
        match self {
            Self::Blur(sigma) => Blur::new(sigma).into(),
            Self::Shadow([dx, dy], sigma, c, alpha) => {
                let c = Color {
                    a: alpha,
                    ..color(c)
                };
                DropShadow::new(Point::new(dx, dy), sigma, c).into()
            }
        }
    }

    fn step(self) -> StepPx {
        match self {
            Self::Blur(sigma) => StepPx::Blur {
                sigma: f64::from(sigma),
            },
            Self::Shadow(offset, sigma, c, alpha) => StepPx::DropShadow {
                offset: offset.map(f64::from),
                sigma: f64::from(sigma),
                color: lr::opaque(c).map(|v| v * f64::from(alpha)),
            },
        }
    }
}

/// [`check_chain_alpha`] với nội dung đục.
fn check_chain_gpu(rig: &mut Rig, fg: [u8; 3], bg: [u8; 3], chain: &[Fx]) -> Image {
    check_chain_alpha(rig, (fg, 1.0), bg, chain)
}

/// Một cảnh `chain` trên hình vuông 32 px màu `fg` alpha `a` giữa đích 96 px, kiểm G-B2, trả ảnh.
fn check_chain_alpha(rig: &mut Rig, (fg, a): ([u8; 3], f32), bg: [u8; 3], chain: &[Fx]) -> Image {
    let what = format!("{fg:?} alpha {a} trên {bg:?}, {chain:?}");
    let fill = Color { a, ..color(fg) };
    let content = list_of(&[solid(rect(32.0, 32.0, 64.0, 64.0), fill)]);
    let list = scene([layer(content, 1.0)
        .with_effects(chain.iter().map(|fx| fx.effect()))
        .expect("chuỗi hợp lệ")]);
    let (image, _) = rig.draw(&list, (96.0, 96.0), 1.0, color(bg));
    let steps: Vec<(StepPx, u32)> = chain
        .iter()
        .map(|fx| (fx.step(), fx.step().full_level()))
        .collect();
    let t = only_record(&what).target.expect("T");
    let (w, h) = ((t.x1 - t.x0) as usize, (t.y1 - t.y0) as usize);
    let (x, y) = ((32 - t.x0) as usize, (32 - t.y0) as usize);
    let lin = lr::load(opaque(fg)).map(|v| v * f64::from(a));
    let content = |upper: bool| {
        let code = [0, 1, 2, 3].map(|c| {
            let v = if c == 3 { lin[c] } else { lr::encode(lin[c]) };
            let (lo, hi) = lr::round_options(v * 255.0, br::STORE_EPS);
            if upper { hi } else { lo }
        });
        let read = br::read_color(code, upper, br::LOAD_EPS);
        br::rect_image(w, h, [x, y, x + 32, y + 32], read)
    };
    let content = Bounds {
        lo: content(false),
        hi: content(true),
    };
    let run = br::run(&content, None, &steps, MODEL).expect("mô hình");
    assert_eq!(
        rig.r.gpu.layer_counts.effect_passes, run.passes,
        "{what}: effect_passes"
    );
    let model = br::composite(opaque(bg), &run.image, 1.0, MODEL).expect("ghép");
    let mut bad = Vec::new();
    for py in 0..96u32 {
        for px in 0..96u32 {
            let got = image.pixel(px, py);
            let (lo, hi) = if contains(t, px, py) {
                let i = (i64::from(py) - t.y0) as usize * w + (i64::from(px) - t.x0) as usize;
                (model.lo[i], model.hi[i])
            } else {
                (opaque(bg), opaque(bg))
            };
            if (0..4).any(|c| got[c] < lo[c] || got[c] > hi[c]) {
                bad.push((px, py, got, lo, hi));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{what}: {} pixel ngoài khoảng (G-B2), đầu: {:?}",
        bad.len(),
        &bad[..bad.len().min(4)]
    );
    image
}

/// G-B2 của `DropShadow`: bóng sắc, `d = 1`, `d > 1`, offset nguyên và lẻ, alpha màu dưới 1, bóng tối và sáng.
#[test]
fn dropshadow_gpu_in_interval() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    for offset in [[0.0, 0.0], [6.0, 9.0], [-7.25, 4.5], [40.0, -3.0]] {
        for sigma in [0.0, 1.0, 4.0, 12.0, 24.0, 48.0] {
            for (fg, bg, c, alpha) in [
                ([220, 40, 40], [255; 3], [0; 3], 0.5),
                ([40, 90, 220], [0; 3], [255, 200, 90], 1.0),
            ] {
                check_chain_gpu(&mut rig, fg, bg, &[Fx::Shadow(offset, sigma, c, alpha)]);
            }
        }
    }
}

/// Bóng dưới nội dung nửa trong suốt: thấy qua nội dung đúng `1 − a` (PB-20).
#[test]
fn dropshadow_under_translucent_content() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    for sigma in [0.0, 3.0, 12.0] {
        for a in [0.25, 0.6] {
            let shadow = Fx::Shadow([5.0, 2.5], sigma, [0, 40, 160], 0.7);
            check_chain_alpha(&mut rig, ([240, 200, 60], a), [255; 3], &[shadow]);
        }
    }
}

/// Bóng sắc tính tay: hình đỏ đục, bóng đen alpha 1 dịch (8, 0) nằm dưới hình và thò ra bên phải 8 px.
#[test]
fn dropshadow_sharp_by_hand() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let red = [220, 40, 40];
    let image = check_chain_gpu(
        &mut rig,
        red,
        [255; 3],
        &[Fx::Shadow([8.0, 0.0], 0.0, [0; 3], 1.0)],
    );
    for (x, want) in [
        (31, [255; 3]),
        (32, red),
        (63, red),
        (64, [0; 3]),
        (71, [0; 3]),
        (72, [255; 3]),
    ] {
        assert_eq!(image.pixel(x, 48), opaque(want), "cột {x}");
    }
}

/// Chuỗi 2–4 bước, và thứ tự bước đổi ảnh (X14 (c)).
#[test]
fn chain_four_steps_in_interval() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let near = Fx::Shadow([3.0, 5.0], 2.0, [0; 3], 0.6);
    let far = Fx::Shadow([-10.5, 12.0], 14.0, [30, 60, 200], 0.8);
    let sharp = Fx::Shadow([4.0, -6.0], 0.0, [200, 0, 90], 1.0);
    let (fg, bg) = ([250, 230, 40], [255; 3]);
    let first = check_chain_gpu(&mut rig, fg, bg, &[near, Fx::Blur(3.0)]);
    let second = check_chain_gpu(&mut rig, fg, bg, &[Fx::Blur(3.0), near]);
    assert!(first.rgba != second.rgba, "thứ tự bước không đổi ảnh");
    check_chain_gpu(&mut rig, fg, bg, &[sharp, far, near]);
    check_chain_gpu(&mut rig, fg, bg, &[near, Fx::Blur(12.0), sharp, far]);
}
