//! Phép đo của mốc 1.5 (`changes/WP-GAME3D.md`): thời gian một ô 3D với 100, 1.000, 10.000 vật và với lưới ở trần 2²².
//! Đăng ký 2026-12-24, TRƯỚC lần chạy đầu; đổi luật sau khi có số thì phải ghi vào `changes/WP-3D.md` mục 14.
//!
//! **Chạy.** Chỉ bản release, trên GPU thật, máy không chạy việc khác:
//! `cargo test --release -p macon-engine --lib --locked gpu::scene3d::tests::timing_tests::scene3d_frame_times -- --ignored --exact
//! --nocapture`. Bản debug hoặc adapter phần mềm thì test dừng, không in số.
//!
//! **Tải.** Ô 1920 × 1080, 4 mẫu. `N` vật là `N` khối hộp dùng chung một lưới, xếp thành khối vuông, mọi vật trong tầm nhìn. Lưới ở
//! trần là một vật có 2²² đỉnh và 2²² tam giác. Ca `0 vật` (chỉ xoá nền) là mức nền của việc submit và chờ.
//!
//! **Số ghi**, mili giây, cho mỗi khung: `cpu` từ lúc lập kế hoạch ô tới khi `queue.submit` trả về; `done` từ cùng mốc tới khi GPU
//! xong. `done` gồm cả `cpu` và lần chờ, nên là cận trên của thời gian GPU. Thời gian tạo lưới ở trần (tới khi GPU
//! nhận đủ dữ liệu) đo riêng, 5 lần, chỉ ghi trung vị, nhỏ nhất và lớn nhất, không có kết luận.
//!
//! **Thứ tự.** Mỗi ca có hai nhãn A và A' giống hệt nhau. Bỏ [`WARMUP`] vòng đầu, rồi [`ROUNDS`] vòng; mỗi vòng vẽ mọi nhãn một lần
//! theo [`order`], nên mỗi nhãn đứng ở mỗi vị trí số lần bằng nhau.
//!
//! **Luật đọc.** Số của một ca là trung vị của A; p95 ghi kèm, không dùng để kết luận.
//! 1. Trung vị A và A' lệch quá 5 % và quá 0,05 ms ([`stable`]) ở `cpu` hay `done` thì ca đó là "chưa đủ dữ liệu". Được chạy lại
//!    cả phép đo một lần; báo cáo cả hai lần.
//! 2. Mốc 1.5 có số khi cả bốn ca có vật đều ổn định. Không có ngưỡng đạt cho thời gian.
//! 3. Ngưỡng đề xuất để xét instancing (WP-GAME3D mục 4): `cpu` ở 10.000 vật lớn hơn [`INSTANCING_CPU_MS`], tức một phần tư khung
//!    60 Hz. Ca không ổn định thì không kết luận.
//!
//! **Không đo ở đây:** khung 2D so với trước (ADR 0020 QĐ-8); tệp này vẽ thẳng pass 3D, không qua khung.

use super::*;

const CELL: (u32, u32) = (1920, 1080);
const WARMUP: usize = 5;
/// Bội của `2 × LABELS` (xem [`order`]).
const ROUNDS: usize = 60;
const OBJECTS: [usize; 4] = [0, 100, 1_000, 10_000];
/// Bốn ca theo số vật và ca lưới ở trần.
const CASES: usize = OBJECTS.len() + 1;
const LABELS: usize = 2 * CASES;
const INSTANCING_CPU_MS: f64 = 1000.0 / 60.0 / 4.0;

/// Thời gian của một khung, mili giây.
#[derive(Clone, Copy)]
struct Times {
    cpu: f64,
    done: f64,
}

/// Nhãn được vẽ ở từng vị trí của vòng `round`: xoay vòng, vòng lẻ đi ngược để nhãn đứng trước cũng đổi.
fn order(round: usize) -> [usize; LABELS] {
    std::array::from_fn(|at| {
        let at = if round % 2 == 1 { LABELS - 1 - at } else { at };
        (at + round / 2) % LABELS
    })
}

fn quantile(samples: &[f64], q: f64) -> f64 {
    let mut sorted = samples.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted[((sorted.len() - 1) as f64 * q).round() as usize]
}

/// Hai trung vị của cùng một ca đủ gần nhau để dùng.
fn stable(a: f64, b: f64) -> bool {
    let gap = (a - b).abs();
    gap <= 0.05 || gap <= 0.05 * a.min(b)
}

/// `count` vật xếp thành khối vuông cạnh 2 quanh gốc, mỗi vật chiếm nửa ô của nó.
fn grid(mesh: MeshHandle, count: usize) -> Vec<SceneObject> {
    let side = (1..).find(|s| s * s * s >= count).unwrap();
    let step = 2.0 / side as f32;
    let at = |i: usize| (i as f32 + 0.5) * step - 1.0;
    let place = |i: usize| Vec3::new(at(i % side), at(i / side % side), at(i / side / side));
    let objects = (0..count).map(|i| SceneObject {
        mesh,
        model: Mat4::from_translation(place(i)) * Mat4::from_scale(Vec3::splat(step / 4.0)),
        color: RED,
    });
    objects.collect()
}

/// Vẽ một ô có `objects` rồi chờ GPU. Trả số vật bị bỏ và thời gian.
fn frame(rig: &mut Rig, size: (u32, u32), objects: &[SceneObject]) -> (u64, Times) {
    let camera = Camera::look_at(
        Vec3::new(2.0, 1.5, 3.5),
        Vec3::ZERO,
        Vec3::Y,
        0.8,
        0.1,
        100.0,
    );
    let light = Light {
        to_light: Vec3::Z,
        diffuse: 0.8,
        ambient: 0.2,
    };
    let scene = Scene {
        camera: &camera.unwrap(),
        light: &light,
        objects,
    };
    let start = Instant::now();
    let mut pins = FramePins::default();
    let mut plan = FramePlan::new();
    rig.pool.begin_frame();
    let cell = SceneCell {
        result: TargetDesc::viewport(size, rig.pool.output()),
        samples: 4,
        clear: [0.0; 4],
        objects: objects.len(),
    };
    cell.plan(&mut plan, &rig.device, &mut rig.pool, &mut pins)
        .unwrap();
    let mut encoder = rig.device.create_command_encoder(&Default::default());
    let frame = SceneFrame {
        device: &rig.device,
        queue: &rig.queue,
        pool: &rig.pool,
        plan: &plan,
        meshes: &rig.meshes,
        timestamps: None,
    };
    rig.pass.ensure(&rig.device, 4);
    let encoded = rig
        .pass
        .encode(&mut encoder, &frame, &plan.passes()[0], &scene);
    rig.queue.submit([encoder.finish()]);
    let cpu = ms(start);
    wait(rig);
    let done = ms(start);
    rig.pool.end_frame(Instant::now, pins);
    (encoded.skipped, Times { cpu, done })
}

fn ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1e3
}

fn wait(rig: &Rig) {
    rig.device
        .poll(wgpu::PollType::wait_indefinitely())
        .unwrap();
}

/// Device của GPU mạnh nhất máy, không nhận adapter phần mềm.
fn hardware_rig() -> Rig {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .expect("adapter");
    let info = adapter.get_info();
    println!("MEASURED scene3d adapter: {info:?}");
    assert_ne!(
        info.device_type,
        wgpu::DeviceType::Cpu,
        "phép đo cần GPU thật"
    );
    let device = pollster::block_on(adapter.request_device(&Default::default()));
    let (device, queue) = device.expect("device");
    Rig::on(device, queue)
}

/// Tạo lưới ở trần 5 lần, in thời gian, trả tay cầm của lần cuối.
fn time_creation(rig: &mut Rig) -> MeshHandle {
    let mesh = largest_mesh();
    let mut times = Vec::new();
    loop {
        let start = Instant::now();
        let handle = rig.mesh(&mesh);
        rig.queue.submit([]);
        wait(rig);
        times.push(ms(start));
        assert_eq!(rig.meshes.status(handle).unwrap(), MeshStatus::Ready);
        if times.len() == 5 {
            println!(
                "MEASURED scene3d tạo lưới ở trần: trung vị {:.2} ms, nhỏ nhất {:.2}, lớn nhất {:.2}",
                quantile(&times, 0.5),
                quantile(&times, 0.0),
                quantile(&times, 1.0)
            );
            return handle;
        }
        // Byte của lưới cũ về trước khi đo lần sau.
        rig.meshes.destroy(handle).unwrap();
        rig.queue.submit([]);
        rig.meshes.note_submit(&rig.queue);
        wait(rig);
        rig.meshes.drain_progress();
        assert_eq!(rig.meshes.bytes(), 0);
    }
}

#[test]
#[ignore = "đo, chạy tay (release, GPU thật)"]
fn scene3d_frame_times() {
    if cfg!(debug_assertions) {
        panic!("chỉ đo bản release");
    }
    let _gpu = crate::gpu::test_gpu();
    let mut rig = hardware_rig();
    let largest = time_creation(&mut rig);
    let small = rig.mesh(&cube(1.0));
    let mut scenes: Vec<_> = OBJECTS.iter().map(|&n| grid(small, n)).collect();
    scenes.push(vec![SceneObject {
        mesh: largest,
        model: Mat4::IDENTITY,
        color: RED,
    }]);

    let mut cpu: [Vec<f64>; LABELS] = Default::default();
    let mut done: [Vec<f64>; LABELS] = Default::default();
    let device = rig.device.clone();
    let ((), errors) = with_frame_scopes(&device, || {
        for round in 0..WARMUP + ROUNDS {
            for label in order(round.saturating_sub(WARMUP)) {
                let (skipped, times) = frame(&mut rig, CELL, &scenes[label / 2]);
                assert_eq!(skipped, 0);
                if round >= WARMUP {
                    cpu[label].push(times.cpu);
                    done[label].push(times.done);
                }
            }
        }
    });
    assert_eq!(errors, Default::default());

    for case in 0..CASES {
        let name = OBJECTS
            .get(case)
            .map_or("lưới ở trần".into(), |n| format!("{n} vật"));
        let mut steady = true;
        for (what, samples) in [("cpu", &cpu), ("done", &done)] {
            let [a, b] = [2 * case, 2 * case + 1].map(|label| quantile(&samples[label], 0.5));
            steady &= stable(a, b);
            let p95 = quantile(&samples[2 * case], 0.95);
            println!("MEASURED scene3d {name} {what}: A {a:.3} ms, A' {b:.3} ms, p95 {p95:.3} ms");
        }
        println!(
            "MEASURED scene3d {name}: {}",
            if steady {
                "ổn định"
            } else {
                "chưa đủ dữ liệu"
            }
        );
        if OBJECTS.get(case) == Some(&10_000) && steady {
            let over = quantile(&cpu[2 * case], 0.5) > INSTANCING_CPU_MS;
            println!("MEASURED scene3d vượt ngưỡng xét instancing: {over}");
        }
    }
}

/// Phần không phụ thuộc máy đo: mọi vật của tải được vẽ, không lỗi GPU.
#[test]
fn the_timed_frame_draws_every_object() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut rig) = Rig::new() else { return };
    let mesh = rig.mesh(&cube(1.0));
    for count in [0, 100] {
        let objects = grid(mesh, count);
        assert_eq!(objects.len(), count);
        let device = rig.device.clone();
        let ((skipped, times), errors) =
            with_frame_scopes(&device, || frame(&mut rig, SIZE, &objects));
        assert_eq!((skipped, errors), (0, Default::default()));
        assert!(0.0 < times.cpu && times.cpu <= times.done);
    }
}

#[test]
fn every_label_takes_every_position_equally_often() {
    let mut seen = [[0; LABELS]; LABELS];
    for round in 0..ROUNDS {
        for (at, label) in order(round).into_iter().enumerate() {
            seen[label][at] += 1;
        }
    }
    assert_eq!(seen, [[ROUNDS / LABELS; LABELS]; LABELS]);
}

#[test]
fn the_reading_rules_match_their_text() {
    assert_eq!(quantile(&[3.0, 1.0, 2.0], 0.5), 2.0);
    assert_eq!(quantile(&[3.0, 1.0, 2.0], 1.0), 3.0);
    // Trong 5 %, hoặc trong 0,05 ms.
    assert!(stable(10.0, 10.4) && stable(10.4, 10.0));
    assert!(!stable(10.0, 10.6) && !stable(10.6, 10.0));
    assert!(stable(0.1, 0.14) && !stable(0.1, 0.16));
}
