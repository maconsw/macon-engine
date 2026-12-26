//! Test GPU của pass hiệu ứng (WP-BLUR 3.5, 3.7, issue #325): kế hoạch của `effect_passes` đi qua `Gpu::encode_plan` thật,
//! không cần bộ vẽ lớp (nội dung là một nút dựng sẵn, target do test cấp).
//!
//! Đích `Rgba16Float` chứa thẳng giá trị tuyến tính, nên ảnh so được với thuật toán `f64` của `graphics::blur_ref` (viết
//! từ văn bản kế hoạch, không gọi mã `gpu/`) mà không lẫn sai số mã sRGB 8 bit của adapter. Cổng 8 bit G-B2 thuộc bl5.

use super::*;
use crate::display_list::RectPrimitive;
use crate::geometry::{Point, Rect, Size};
use crate::gpu::TargetFormat;
use crate::gpu::effect_draw::hooks::set_slots_per_chunk;
use crate::gpu::effect_passes::push_effect_passes;
use crate::gpu::effect_plan::{EffectTargets, StepPx, effect_targets};
use crate::gpu::format_tests::software_device;
use crate::gpu::plan::PassDesc;
use crate::graphics::blur_ref::{self as br, Bounds, Plane};

const WIDE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Cỡ `T`.
const SIZE: (u32, u32) = (96, 80);
/// Một bước của `f16` ngay dưới 1: mỗi lần ghi target lệch nhiều nhất chừng này, kể cả adapter cắt thay vì làm tròn.
const HALF_STEP: f64 = 1.0 / 2048.0;

/// Ảnh đọc ngược, bit `f16` từng kênh.
type Texels = Vec<[u16; 4]>;

/// Một nút của khung: nội dung và chuỗi `(bước, bậc)`. `half`: target trung gian là nửa số thực, như target mờ của backdrop
/// (ảnh nội dung vẫn theo định dạng đích).
struct Node {
    list: DisplayList,
    chain: Vec<(StepPx, u32)>,
    half: bool,
}

fn blur(sigma: f32) -> StepPx {
    StepPx::Blur { sigma }
}

fn shadow(offset: [f32; 2], sigma: f32, color: Color) -> StepPx {
    StepPx::DropShadow {
        offset,
        sigma,
        color,
    }
}

/// Hình trong suốt một phần chồng hình đục, cạnh lệch lưới hạ mẫu, một vạch 1 px và một hình sát mép `T`. `shift` đổi
/// nội dung giữa các nút.
fn content(shift: f32) -> DisplayList {
    let mut list = DisplayList::new();
    for ([x, y, w, h], color) in [
        ([21.0, 17.0, 34.0, 29.0], Color::new(0.9, 0.2, 0.1, 1.0)),
        ([43.0, 30.0, 27.0, 33.0], Color::new(0.1, 0.4, 0.9, 0.5)),
        ([10.0, 66.0, 61.0, 1.0], Color::WHITE),
        ([85.0, 3.0, 11.0, 13.0], Color::new(0.2, 0.8, 0.3, 0.75)),
    ] {
        list.push_rect(RectPrimitive::new(
            Rect::new(Point::new(x - shift, y + shift), Size::new(w, h)),
            color,
        ));
    }
    list
}

/// [`render_bytes`] trên đích `WIDE`, ảnh theo từng kênh `f16`.
fn render(gpu: &mut Gpu, nodes: &[Node]) -> (Vec<Texels>, u32) {
    assert_eq!(gpu.targets.format(), WIDE);
    let texel = |t: &[u8; 8]| [0, 2, 4, 6].map(|i| u16::from_le_bytes([t[i], t[i + 1]]));
    let (images, passes) = render_bytes(gpu, nodes);
    let texels = |image: Vec<u8>| image.as_chunks::<8>().0.iter().map(texel).collect();
    (images.into_iter().map(texels).collect(), passes)
}

/// Vẽ mọi nút trong MỘT khung và đọc ngược byte ảnh cuối của từng nút; trả thêm số render pass của khung.
fn render_bytes(gpu: &mut Gpu, nodes: &[Node]) -> (Vec<Vec<u8>>, u32) {
    gpu.begin_plan();
    gpu.targets.begin_frame();
    gpu.paint.begin_frame();
    gpu.path.begin_frame();
    let format = gpu.targets.output();
    let mut plan = FramePlan::new();
    let mut children = Vec::new();
    let mut slot = 0;
    let mut shown = Vec::new();
    for (i, node) in (0u32..).zip(nodes) {
        let mut declare = |plan: &mut FramePlan, desc: TargetDesc, kind| {
            let desc = TargetDesc {
                usage: desc.usage.union(TargetUsage::COPY_SRC),
                ..desc
            };
            let slot = gpu
                .targets
                .acquire(&gpu.core.device, desc, kind, &mut gpu.frame_pins)
                .expect("cấp ô");
            let id = plan.declare(desc, kind, slot).expect("khai target");
            (TargetRef::Transient(id), slot)
        };
        let desc = TargetDesc::viewport(SIZE, format);
        let (into, into_slot) = declare(&mut plan, desc, TargetKind::Layer);
        let (steps, divisors): (Vec<_>, Vec<_>) = node.chain.iter().copied().unzip();
        let between = if node.half {
            TargetFormat::Rgba16Float
        } else {
            format
        };
        let descs = effect_targets(&steps, &divisors, SIZE, between);
        let mut transient = |desc| declare(&mut plan, desc, TargetKind::EffectTransient).0;
        let targets = EffectTargets {
            x: descs.x.map(&mut transient),
            z: descs.z.map(&mut transient),
            low: descs
                .low
                .iter()
                .map(|&(d, pair)| (d, pair.map(&mut transient)))
                .collect(),
        };
        plan.push(PassDesc {
            target: into,
            load: Load::Clear([0.0; 4]),
            store: Store::Store,
            resolve_to: None,
            depth: None,
            region: PixelRect::full(SIZE),
            reads: Vec::new(),
            work: PassWork::Draw(LayerIndex(i)),
            group: PassGroup::Layer,
        });
        shown.push(push_effect_passes(
            &mut plan, &steps, &divisors, SIZE, into, &targets, &mut slot,
        ));
        let (built, _) = gpu.build_layer(&node.list, None, 1.0, SIZE, false, ImageArea::Own, false);
        children.push(ChildLayer {
            built,
            slot: into_slot,
            size: SIZE,
            clear: Color::new(0.0, 0.0, 0.0, 0.0),
            kind: NodeKind::Layer,
            children: 0,
            scene: None,
        });
    }
    let empty = DisplayList::new();
    let (root, _) = gpu.build_layer(&empty, None, 1.0, SIZE, false, ImageArea::Own, false);
    gpu.path.end_frame(1.0, SIZE);
    // `K10` đòi ảnh cuối được cha đọc; ở đây test chép nó ra. Các luật khác: `effect_passes/tests.rs`.
    gpu.advance(PlanStep::Validate { ok: true });
    // Không pass nào vẽ lên đích của khung.
    let surface = gpu.core.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("effect test surface"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: WIDE,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let surface = surface.create_view(&wgpu::TextureViewDescriptor::default());
    let before = gpu.work.passes;
    let direct = Decision::direct(DirectReason::Disabled);
    let skipped = vec![false; nodes.len()];
    gpu.encode_plan(
        &plan, &surface, None, direct, root, children, &skipped, None,
    );
    let passes = gpu.work.passes - before;
    let (width, height) = SIZE;
    let row = width * format.bytes_per_pixel() as u32;
    let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let mut buffers = Vec::new();
    for target in shown {
        let TargetRef::Transient(id) = target else {
            panic!("ảnh cuối là target tạm");
        };
        let slot = plan.transients()[usize::from(id.0)].slot;
        let buffer = gpu.core.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("effect test readback"),
            size: u64::from(padded * height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        gpu.encode_in_frame(|gpu, encoder| {
            encoder.copy_texture_to_buffer(
                gpu.targets.view(slot).texture().as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(padded),
                        rows_per_image: None,
                    },
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
        });
        buffers.push(buffer);
    }
    gpu.submit_frame(&Instant::now);
    for buffer in &buffers {
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    }
    gpu.core
        .device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let images = buffers
        .iter()
        .map(|buffer| {
            let view = buffer.slice(..).get_mapped_range().expect("mapped");
            let rows = view.chunks(padded as usize);
            rows.flat_map(|line| &line[..row as usize])
                .copied()
                .collect()
        })
        .collect();
    (images, passes)
}

/// Giá trị của một `f16` hữu hạn.
fn half(bits: u16) -> f64 {
    let (exponent, fraction) = (i32::from((bits >> 10) & 31), f64::from(bits & 1023));
    assert!(exponent < 31, "không hữu hạn: {bits:#06x}");
    let magnitude = if exponent == 0 {
        fraction * 2f64.powi(-24)
    } else {
        (1.0 + fraction / 1024.0) * 2f64.powi(exponent - 15)
    };
    if bits >> 15 == 1 {
        -magnitude
    } else {
        magnitude
    }
}

/// Bốn mặt phẳng tuyến tính của ảnh.
fn planes(image: &Texels) -> br::Rgba {
    let (w, h) = (SIZE.0 as usize, SIZE.1 as usize);
    [0, 1, 2, 3].map(|c| Plane::new(w, h, image.iter().map(|t| half(t[c])).collect()))
}

/// Bước của mô hình tham chiếu.
fn model(step: StepPx) -> br::StepPx {
    match step {
        StepPx::Blur { sigma } => br::StepPx::Blur {
            sigma: f64::from(sigma),
        },
        StepPx::DropShadow {
            offset,
            sigma,
            color,
        } => {
            let a = f64::from(color.a);
            let linear = |v: f32| crate::graphics::layer_ref::decode(f64::from(v)) * a;
            br::StepPx::DropShadow {
                offset: offset.map(f64::from),
                sigma: f64::from(sigma),
                color: [linear(color.r), linear(color.g), linear(color.b), a],
            }
        }
    }
}

fn wide_gpu() -> Option<Gpu> {
    let (device, queue) = software_device()?;
    Some(Gpu::new(device, queue, WIDE).expect("bộ vẽ 8 B/px"))
}

/// #325: mọi loại pass của bảng P-B vẽ ra đúng ảnh của thuật toán, ở mọi bậc `d`, cả bậc hạ và nhân dài nhất.
#[test]
fn effect_passes_match_reference() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = wide_gpu() else {
        return;
    };
    let red = Color::new(0.8, 0.1, 0.3, 0.6);
    let black = Color::BLACK;
    let plain = Node {
        list: content(0.0),
        chain: Vec::new(),
        half: false,
    };
    let (images, passes) = render(&mut gpu, &[plain]);
    assert_eq!(passes, 1, "không bước nào: chỉ pass nội dung");
    let source = planes(&images[0]);
    assert!(source[3].v.contains(&1.0) && source[3].v.contains(&0.0));
    let mut worst_of_all = 0.0f64;
    for chain in [
        vec![(blur(0.25), 1)],
        vec![(blur(3.0), 1)],
        vec![(blur(8.0), 1)],
        vec![(blur(12.0), 2)],
        vec![(blur(24.0), 4)],
        vec![(blur(48.0), 8)],
        vec![(blur(256.0), 8)],
        vec![(blur(3.0), 2)],
        vec![(blur(3.0), 8)],
        vec![(shadow([5.0, -3.0], 0.0, red), 1)],
        vec![(shadow([2.5, -3.25], 0.0, red), 1)],
        vec![(shadow([-4.75, 6.5], 4.0, red), 1)],
        vec![(shadow([7.25, 2.0], 12.0, black), 2)],
        vec![(shadow([-9.0, -5.5], 40.0, red), 8)],
        vec![
            (blur(2.0), 1),
            (shadow([3.0, 4.0], 5.0, black), 1),
            (blur(12.0), 2),
            (shadow([-6.5, 0.0], 0.0, red), 1),
        ],
    ] {
        let node = Node {
            list: content(0.0),
            chain: chain.clone(),
            half: false,
        };
        let (images, passes) = render(&mut gpu, &[node]);
        let steps: Vec<_> = chain.iter().map(|&(s, d)| (model(s), d)).collect();
        let input = Bounds::exact(source.clone());
        let want = br::run(&input, None, &steps, br::Store::Exact).expect("mô hình");
        assert_eq!(passes, 1 + want.passes, "{chain:?}: số pass");
        // Mỗi pass một lần ghi; cộng một bước cho sai số `f32` trong shader.
        let tolerance = f64::from(want.passes + 1) * HALF_STEP;
        let got = planes(&images[0]);
        let (mut worst, mut moved) = (0.0f64, 0.0f64);
        for c in 0..4 {
            for ((g, w), s) in got[c].v.iter().zip(&want.image.lo[c].v).zip(&source[c].v) {
                worst = worst.max((g - w).abs());
                moved = moved.max((g - s).abs());
            }
        }
        println!("MEASURED effect {chain:?}: lệch nhiều nhất {worst:.6}");
        assert!(worst <= tolerance, "{chain:?}: lệch {worst}");
        assert!(
            moved > tolerance || chain == [(blur(0.25), 1)],
            "{chain:?}: ảnh không đổi"
        );
        worst_of_all = worst_of_all.max(worst);
    }
    println!("MEASURED effect: lệch nhiều nhất của mọi chuỗi {worst_of_all:.6}");
}

/// Đưa móc khối uniform về mặc định khi test kết thúc.
struct Chunks;

impl Drop for Chunks {
    fn drop(&mut self) {
        set_slots_per_chunk(None);
    }
}

/// I-B13: bốn nút với bước khác nhau trong một khung, mỗi nút bằng từng bit ảnh của nó vẽ một mình; khối uniform 3 ô (cắt
/// giữa các bước) cho cùng ảnh.
#[test]
fn effect_nodes_share_a_frame_without_mixing() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = wide_gpu() else {
        return;
    };
    let nodes = || {
        [
            vec![(blur(2.0), 1)],
            vec![(shadow([3.0, 1.5], 6.0, Color::BLACK), 1)],
            vec![(blur(12.0), 2), (blur(5.0), 1)],
            vec![(shadow([-4.0, 2.0], 40.0, Color::WHITE), 8)],
        ]
        .into_iter()
        .zip([0.0, 2.0, 5.0, 9.0])
        .map(|(chain, shift)| Node {
            list: content(shift),
            chain,
            half: false,
        })
    };
    let (together, passes) = render(&mut gpu, &nodes().collect::<Vec<_>>());
    assert_eq!(passes, 4 + 2 + 3 + 6 + 4);
    let alone: Vec<Texels> = nodes()
        .map(|node| render(&mut gpu, &[node]).0.remove(0))
        .collect();
    assert!(together == alone, "ảnh trong khung chung khác ảnh vẽ riêng");
    let _reset = Chunks;
    set_slots_per_chunk(Some(3));
    let (split, _) = render(&mut gpu, &nodes().collect::<Vec<_>>());
    assert!(split == together, "khối 3 ô khác khối mặc định");
}

/// ADR 0019 mục 12: trong một khung có cả bộ lọc trên target định dạng đích và chuỗi trên target nửa số thực, mỗi pass dùng
/// pipeline của định dạng nó ghi (sai thì wgpu báo lỗi validation, test panic). Bộ nửa số thực chỉ tạo khi có target như
/// vậy, và bộ lọc 8 bit cho từng byte như khi vẽ một mình.
#[test]
fn each_effect_pass_uses_the_pipelines_of_its_target_format() {
    let _gpu = crate::gpu::test_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let renderer = |format| Gpu::new(device.clone(), queue.clone(), format).expect("bộ vẽ");
    let node = |chain: &[(StepPx, u32)], half| Node {
        list: content(0.0),
        chain: chain.to_vec(),
        half,
    };
    let filters = [(blur(3.0), 1), (shadow([3.0, 1.5], 12.0, Color::BLACK), 2)];
    // `Down`, `H`, `V` ghi nửa số thực rồi `Up` ghi đích; bước sau: `H` nửa số thực, `V` đích.
    let chain = [(blur(12.0), 2), (blur(2.0), 1)];

    let mut gpu = renderer(wgpu::TextureFormat::Rgba8UnormSrgb);
    render_bytes(&mut gpu, &[node(&[], false)]);
    assert_eq!(gpu.effects.built(), [false, false], "khung không hiệu ứng");
    let (narrow, _) = render_bytes(&mut gpu, &[node(&filters, false), node(&chain, false)]);
    assert_eq!(gpu.effects.built(), [true, false], "khung chỉ có bộ lọc");
    let (mixed, passes) = render_bytes(&mut gpu, &[node(&chain, true), node(&filters, false)]);
    assert_eq!(gpu.effects.built(), [true, true], "khung có cả hai");
    assert_eq!(passes, 2 + (4 + 2) + (2 + 4));
    assert!(mixed[1] == narrow[0], "bộ lọc 8 bit đổi ảnh");
    assert!(mixed[0] != narrow[1], "chuỗi nửa số thực vẽ như 8 bit");

    // Bộ vẽ khác, thứ tự ngược: cùng ảnh.
    let mut gpu = renderer(wgpu::TextureFormat::Rgba8UnormSrgb);
    let (swapped, _) = render_bytes(&mut gpu, &[node(&filters, false), node(&chain, true)]);
    assert!(swapped[0] == mixed[1] && swapped[1] == mixed[0]);

    // Đích vốn là `Rgba16Float`: một bộ là đủ.
    let mut gpu = renderer(WIDE);
    render_bytes(&mut gpu, &[node(&chain, true)]);
    assert_eq!(gpu.effects.built(), [true, false], "đích nửa số thực");
}
