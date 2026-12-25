//! Phép đo của E-D4 bước 3 (`changes/E-D3.md` mục 11.6, ADR 0017 QĐ-9.2): thời gian một khung theo đường D, F, P và C ở nhiều mức
//! damage, để chốt `T_partial`. Đăng ký 2026-12-25, TRƯỚC lần chạy đầu.
//!
//! **Chạy.** Chỉ bản release, trên GPU thật, máy không chạy việc khác:
//! `cargo test --release -p macon-engine --lib --locked
//! gpu::window_scene_tests::timing_tests::window_scene_frame_times -- --ignored --exact --nocapture`. Bản debug hoặc adapter phần
//! mềm thì test dừng, không in số.
//!
//! **Tải.** Lưới 10 × 10 ô, mỗi ô một segment (thẻ bo góc có viền và bóng, một gradient, một dòng chữ). Một khung đổi màu `k` ô liền
//! nhau, `k` là phần trăm damage danh nghĩa; damage thật được in cạnh số. Đích là texture đại diện, không có cửa sổ: KHÔNG gồm
//! present và trình ghép của hệ điều hành.
//!
//! **Số ghi**, mili giây mỗi khung: `cpu` từ đầu lần thử tới khi submit trả về; `done` từ cùng mốc tới khi GPU xong, gồm lần chép
//! hay blit. Trước mỗi khung đo có một khung không đo, đưa `R` về nội dung chưa đổi, và một lần chờ GPU rảnh.
//!
//! **Thứ tự.** Mỗi ca có hai nhãn A và A' giống hệt nhau. Bỏ [`WARMUP`] vòng đầu rồi [`ROUNDS`] vòng, thứ tự nhãn xoay theo vòng.
//!
//! **Luật đọc.** Số của một ca là trung vị của A. A và A' lệch quá 5 % và quá 0,05 ms thì ca đó "chưa đủ dữ liệu". `T_partial`
//! là mức damage lớn nhất mà `done` của P không lớn hơn `done` của D ở CẢ hai cỡ; không có mức nào thì không mở cờ cho cửa sổ.

use super::*;
use crate::display_list::{SegmentKey, SegmentPrimitive, TextPrimitive};
use crate::gpu::damage_tests::FONT;
use crate::gpu::retained::policy::{NEVER_LARGE, PathCaps};
use crate::graphics::effect::BoxShadow;
use crate::graphics::gradient::{GradientStop, LinearGradient, Paint, Spread};
use crate::text::TextStyle;

const SIZES: [(u32, u32); 2] = [(1280, 800), (2560, 1440)];
const DAMAGE: [usize; 5] = [1, 5, 25, 50, 100];
const WARMUP: usize = 5;
const ROUNDS: usize = 40;

/// Một bộ vẽ cho mỗi cách vẽ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Direct,
    Full,
    Partial,
    PartialBlit,
}

const WAYS: [Way; 4] = [Way::Direct, Way::Full, Way::Partial, Way::PartialBlit];

/// Một ca: cách vẽ và số ô đổi (0: đường C).
type Case = (Way, usize);

fn cases() -> Vec<Case> {
    let changed = DAMAGE.iter().flat_map(|&k| WAYS.map(|way| (way, k)));
    let still = [(Way::Direct, 0), (Way::Partial, 0), (Way::PartialBlit, 0)];
    changed.chain(still).collect()
}

/// Lưới ô phủ khung `size`; `changed` ô đầu có màu khác.
fn grid(size: (u32, u32), changed: usize) -> DisplayList {
    let (w, h) = (size.0 as f32 / 10.0, size.1 as f32 / 10.0);
    let mut list = DisplayList::new();
    for i in 0..100 {
        // 25 ô là một khối 5 × 5, không phải hai hàng rưỡi.
        let block = changed == 25 && i % 10 < 5 && i / 10 < 5;
        let hot = block || (changed != 25 && i < changed);
        let (x, y) = ((i % 10) as f32 * w, (i / 10) as f32 * h);
        let card = rect(x + 6.0, y + 6.0, w - 12.0, h - 12.0);
        let color = if hot {
            Color::rgb(0.5, 0.2, 0.2)
        } else {
            Color::rgb(0.2, 0.2, 0.3)
        };
        let shadow = BoxShadow::new(Point::new(0.0, 1.0), 2.0, Color::BLACK);
        let ramp = LinearGradient::new(
            Point::new(x, y),
            Point::new(x + w, y),
            vec![
                GradientStop::new(0.0, color),
                GradientStop::new(1.0, Color::WHITE),
            ],
            Spread::Clamp,
        );
        let mut cell = DisplayList::new();
        cell.push_rect(
            RectPrimitive::new(card, color)
                .rounded(8.0)
                .bordered(1.0, Color::WHITE)
                .with_shadow(shadow),
        );
        cell.push_rect(
            RectPrimitive::new(rect(x + 12.0, y + h - 20.0, w - 24.0, 6.0), color)
                .with_paint(Paint::Linear(ramp.expect("gradient"))),
        );
        cell.push_text(TextPrimitive::new(
            Point::new(x + 14.0, y + 12.0),
            "Hàm gỡ",
            Color::WHITE,
            TextStyle::new(14.0),
        ));
        list.push_segment(SegmentPrimitive::new(SegmentKey(i as u64), cell));
    }
    list
}

fn sides(gpu: &(wgpu::Device, wgpu::Queue)) -> Vec<Side> {
    WAYS.iter()
        .map(|&way| {
            let kind = if way == Way::PartialBlit {
                Kind::Blit
            } else {
                Kind::Copy
            };
            let mut side = Side::new(gpu, way != Way::Direct, kind, FORMATS[0]);
            if way == Way::Full {
                side.gpu.path_caps = PathCaps::default();
            }
            side
        })
        .collect()
}

#[derive(Clone, Copy)]
struct Times {
    cpu: f64,
    done: f64,
}

fn wait(side: &Side) {
    side.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
}

/// Một khung không đọc ảnh về.
fn timed(side: &mut Side, shot: Shot<'_>, text: &mut TextSystem) -> (FrameWork, Times) {
    let target = side.surface(shot.size);
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let health = side.gpu.textures.health();
    side.attempt += 1;
    let start = Instant::now();
    begin_attempt(&mut side.gpu, &health, side.attempt, ProfileLevel::Counters);
    side.gpu.begin_window_scene();
    side.gpu.open_texture_attempt();
    side.gpu.draw_to_surface(
        &view,
        &target,
        shot.clear,
        shot.list,
        Some(text),
        shot.scale,
        shot.size,
    );
    side.gpu.submit_frame(&Instant::now);
    let ms = |start: Instant| start.elapsed().as_secs_f64() * 1e3;
    let cpu = ms(start);
    wait(side);
    let done = ms(start);
    settle_frame(&mut side.gpu, None, false);
    (side.gpu.end_attempt(), Times { cpu, done })
}

/// Khung đo của `case`, sau khung đưa `R` về nội dung chưa đổi. Kiểm khung đi đúng đường mà ca nói.
fn measure(
    sides: &mut [Side],
    (way, changed): Case,
    size: (u32, u32),
    text: &mut TextSystem,
) -> (FrameWork, Times) {
    let at = WAYS.iter().position(|&w| w == way).expect("way");
    let side = &mut sides[at];
    let frame = |list| Shot {
        list,
        size,
        scale: 1.0,
        clear: Color::BLACK,
    };
    let (base, hot) = (grid(size, 0), grid(size, changed));
    // Hai khung: khung đầu của một cỡ mới không có `R`.
    timed(side, frame(&base), text);
    timed(side, frame(&base), text);
    let (work, times) = timed(side, frame(&hot), text);
    let path = work.render_path.expect("đường");
    let want = match (way, changed) {
        (Way::Direct, _) => Direct,
        (Way::Full, _) => RetainedFull,
        (_, 0) => RetainedCopyOnly,
        _ => RetainedPartial,
    };
    assert_eq!(path, want, "{way:?} {changed}: {:?}", work.direct_reason);
    (work, times)
}

fn median(samples: &[f64]) -> f64 {
    let mut sorted = samples.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted[sorted.len() / 2]
}

fn stable(a: f64, b: f64) -> bool {
    (a - b).abs() <= (0.05 * a.max(b)).max(0.05)
}

/// Bỏ ngưỡng 25 % và chuỗi 4 khung trong lúc đo, để đo được P và F ở mọi mức.
struct NoThreshold;

impl NoThreshold {
    fn set() -> Self {
        NEVER_LARGE.with(|c| c.set(true));
        Self
    }
}

impl Drop for NoThreshold {
    fn drop(&mut self) {
        NEVER_LARGE.with(|c| c.set(false));
    }
}

/// Mọi ca đi đúng đường của nó, trên adapter phần mềm và cỡ nhỏ (không đo).
#[test]
fn every_timed_case_takes_the_path_it_names() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    let _all = NoThreshold::set();
    let mut text = TextSystem::with_font_data(FONT.to_vec()).expect("font");
    let mut sides = sides(&gpu);
    for case in cases() {
        measure(&mut sides, case, (640, 400), &mut text);
    }
}

#[test]
#[ignore = "đo, chạy tay (release, GPU thật)"]
fn window_scene_frame_times() {
    if cfg!(debug_assertions) {
        panic!("chỉ đo bản release");
    }
    let _gpu = test_gpu();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .expect("adapter");
    let info = adapter.get_info();
    println!("MEASURED window-scene adapter: {info:?}");
    assert_ne!(
        info.device_type,
        wgpu::DeviceType::Cpu,
        "phép đo cần GPU thật"
    );
    let gpu = pollster::block_on(adapter.request_device(&Default::default())).expect("device");
    let _all = NoThreshold::set();
    let mut text = TextSystem::with_font_data(FONT.to_vec()).expect("font");
    let cases = cases();
    let labels = 2 * cases.len();
    for size in SIZES {
        let mut sides = sides(&gpu);
        let mut samples = vec![(Vec::new(), Vec::new()); labels];
        let mut damage = vec![0.0; cases.len()];
        for round in 0..WARMUP + ROUNDS {
            for at in 0..labels {
                let at = if round % 2 == 1 { labels - 1 - at } else { at };
                let label = (at + round) % labels;
                let case = label % cases.len();
                let (work, times) = measure(&mut sides, cases[case], size, &mut text);
                damage[case] = work.damage_fraction;
                if round >= WARMUP {
                    samples[label].0.push(times.cpu);
                    samples[label].1.push(times.done);
                }
            }
        }
        for (i, (way, changed)) in cases.iter().enumerate() {
            let [a, b] = [i, i + cases.len()]
                .map(|label| (median(&samples[label].0), median(&samples[label].1)));
            let verdict = if stable(a.0, b.0) && stable(a.1, b.1) {
                "ổn định"
            } else {
                "chưa đủ dữ liệu"
            };
            println!(
                "MEASURED window-scene {}x{} {way:?} {changed}% (damage {:.2}%): cpu {:.3} ms, done {:.3} ms; A' {:.3}, {:.3}; {verdict}",
                size.0,
                size.1,
                damage[i] * 100.0,
                a.0,
                a.1,
                b.0,
                b.1
            );
        }
    }
}
