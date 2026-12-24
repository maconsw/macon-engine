//! T30 và T46 của `changes/WP-T3.md`: ma trận trạng thái × lời gọi, qua `Context::service` xuống `Gpu` của cửa sổ, và lượt
//! phát `PlatformEvent::TextureStatus` trên `Gpu` đó.

use super::context::Gpu;
use super::textures::{Fault, FaultPoint, arm_fault};
use super::window_texture_tests::{frame, gpu_done, image, texture_fields, window};
use crate::error::Error;
use crate::graphics::texture::{TextureFailure, TextureHandle, TextureStatus};
use crate::runtime::event::PlatformEvent;
use crate::runtime::resources::tests::with_context;
use crate::runtime::resources::{ResourceService, TextureTurns};

/// Kết quả, trạng thái sau đó, revision, damage (mục), byte sống, byte chờ, sự kiện.
type Row = (
    &'static str,
    &'static str,
    Option<i64>,
    i64,
    i64,
    i64,
    Option<&'static str>,
);

const BYTES: i64 = 16;
const INVALID: &str = "InvalidHandle";

/// Bảng 3.3, chép tay.
fn contract(op: &str, state: &str) -> Row {
    let dead: Row = (INVALID, INVALID, None, 0, 0, 0, None);
    let ready = Some("Ready");
    match (op, state) {
        ("create", _) => ("Ok", "Pending", Some(1), 1, BYTES, 0, ready),
        ("create_blocking", _) => ("Ok", "Ready", Some(1), 1, BYTES, 0, ready),
        (_, "D0" | "D" | "DG" | "X") => dead,
        ("update", "P" | "PU" | "R") => ("Ok", "Pending", Some(1), 1, 0, 0, ready),
        ("update_blocking", "P" | "PU" | "R") => ("Ok", "Ready", Some(1), 1, 0, 0, ready),
        ("update" | "update_blocking", "F") => {
            (INVALID, "Failed(Validation)", Some(0), 0, 0, 0, None)
        }
        ("destroy", "P") => ("Ok", INVALID, None, -1, -BYTES, BYTES, None),
        ("destroy", _) => ("Ok", INVALID, None, 1, -BYTES, BYTES, None),
        ("read", "P" | "PU") => ("Pending", "Pending", Some(0), 0, 0, 0, ready),
        ("read", "R") => ("Ready", "Ready", Some(0), 0, 0, 0, None),
        ("read", "F") => (
            "Failed(Validation)",
            "Failed(Validation)",
            Some(0),
            0,
            0,
            0,
            None,
        ),
        other => panic!("{other:?}"),
    }
}

fn error(e: &Error) -> String {
    match e {
        Error::InvalidHandle(_) => INVALID.into(),
        Error::DeviceLost(_) => "DeviceLost".into(),
        other => format!("{other:?}"),
    }
}

fn label(result: Result<TextureStatus, Error>) -> String {
    result.map_or_else(|e| error(&e), |status| format!("{status:?}"))
}

/// Dựng trạng thái như bảng 3.1. Báo cáo của phần dựng đã lấy hết.
fn setup(gpu: &mut Gpu, state: &str) -> TextureHandle {
    let img = image(2, [1, 2, 3, 255]);
    if state == "F" {
        arm_fault(FaultPoint::Make, Fault::Validation);
    }
    let texture = gpu.create_texture(&img).expect("accepted");
    if !["P", "D0"].contains(&state) {
        assert_eq!(gpu.textures.flush().expect("flush").len(), 1);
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
}

#[test]
fn texture_call_matrix_matches_the_contract() {
    let _gpu = crate::gpu::test_gpu();
    let img = image(2, [9, 8, 7, 255]);
    // X: tay cầm của bộ vẽ này, trùng số ô với texture sống ở bộ vẽ đang xét.
    let Some(mut other) = window() else { return };
    let foreign = setup(&mut other, "R");
    let Some(mut gpu) = window() else { return };
    for state in ["P", "PU", "R", "F", "D0", "D", "DG", "X"] {
        for op in [
            "create",
            "create_blocking",
            "update",
            "update_blocking",
            "destroy",
            "read",
        ] {
            let own = setup(&mut gpu, state);
            let texture = if state == "X" { foreign } else { own };
            let before = gpu.textures.observe(texture);
            let (result, target) = with_context(Some(&mut gpu), |ctx| {
                let service: &mut dyn ResourceService = ctx.service().expect("a renderer");
                let unit = |r: Result<(), Error>| r.map_or_else(|e| error(&e), |()| "Ok".into());
                let new = |r: Result<TextureHandle, Error>| {
                    let texture = r.expect("room for a small texture");
                    ("Ok".to_string(), texture)
                };
                match op {
                    "create" => new(service.create_texture(&img)),
                    "create_blocking" => new(service.create_texture_blocking(&img)),
                    "update" => (unit(service.update_texture(texture, (0, 0), &img)), texture),
                    "update_blocking" => (
                        unit(service.update_texture_blocking(texture, (0, 0), &img)),
                        texture,
                    ),
                    "destroy" => (unit(service.destroy_texture(texture)), texture),
                    _ => {
                        assert!(service.max_texture_dimension().is_some_and(|d| d >= 2048));
                        let status = label(service.texture_status(texture));
                        let info = label(service.texture_info(texture).map(|i| i.status));
                        assert_eq!(info, status, "{state} x {op}");
                        (status, texture)
                    }
                }
            });
            let created = op.starts_with("create");
            let before = if created {
                before.before_create()
            } else {
                before
            };
            let (revision, damage, live, pending, noted, waits) =
                gpu.textures.observe(target).since(before);
            let after = with_context(Some(&mut gpu), |ctx| {
                label(ctx.service().and_then(|s| s.texture_status(target)))
            });
            let events = gpu.textures.flush().expect("flush");
            let mut events = events.iter().filter(|(t, _)| *t == target);
            let event = events.next().map(|(_, status)| format!("{status:?}"));
            assert_eq!(events.next(), None, "{state} x {op}");
            let got = (
                result.as_str(),
                after.as_str(),
                revision,
                damage,
                live,
                pending,
                event.as_deref(),
            );
            assert_eq!(got, contract(op, state), "{state} x {op}");
            assert_eq!((noted, waits), (false, 0), "{state} x {op}");
            // Ô kế tiếp bắt đầu sạch: không texture sống, không byte chờ, không damage.
            for live in [own, target] {
                let _ = gpu.destroy_texture(live);
            }
            frame(&mut gpu);
            gpu_done(&gpu);
            frame(&mut gpu);
        }
    }
}

/// Mở một lượt phát rồi lấy hết sự kiện của nó.
fn turn(gpu: &mut Gpu) -> Vec<PlatformEvent> {
    let until = gpu.open_turn();
    let events = std::iter::from_fn(|| gpu.next_event(until)).collect();
    assert!(!gpu.has_work(until), "nothing is left for another turn");
    events
}

/// T46 (B1, B2), hàng DG của "lượt phát": lượt phát trả byte của texture đã huỷ khi GPU đã xong submit sau lần huỷ, không trả
/// trước đó, và không chờ GPU. Khung kế tiếp không cần tới.
#[test]
fn turn_returns_finished_texture_bytes() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let texture = setup(&mut gpu, "D");
    let bytes = |gpu: &Gpu| {
        (
            gpu.textures.bytes(),
            gpu.textures.ledger().pending_release(),
        )
    };
    assert_eq!(turn(&mut gpu), []);
    assert_eq!(bytes(&gpu), (16, 16), "no submit after the destroy");
    frame(&mut gpu);
    gpu_done(&gpu);
    assert_eq!(bytes(&gpu), (16, 16), "finished, not yet processed");
    let before = gpu.textures.observe(texture);
    assert_eq!(turn(&mut gpu), []);
    assert_eq!(bytes(&gpu), (0, 0));
    let change = gpu.textures.observe(texture).since(before);
    assert_eq!(change, (None, 0, 0, -BYTES, false, 0));
}

/// Mọi hàng "lượt phát" của bảng 3.3 trừ N và H0 (`turn_without_a_renderer_sends_nothing`): trạng thái sau đó, revision,
/// damage, byte sống, byte chờ, đã ghi nhận mất device, sự kiện. Lượt thứ hai không phát lại gì.
#[test]
fn window_turn_matches_the_contract() {
    const LOST: &str = "DeviceLost";
    let _gpu = crate::gpu::test_gpu();
    let Some(mut other) = window() else { return };
    let foreign = setup(&mut other, "R");
    let ready = Some(TextureStatus::Ready);
    let lost = Some(TextureStatus::Failed(TextureFailure::DeviceLost));
    let gone = (INVALID, None, 0, 0, 0, false, None);
    let rows = [
        ("P", ("Ready", Some(0), 0, 0, 0, false, ready)),
        ("PU", ("Ready", Some(0), 0, 0, 0, false, ready)),
        ("R", ("Ready", Some(0), 0, 0, 0, false, None)),
        ("F", ("Failed(Validation)", Some(0), 0, 0, 0, false, None)),
        ("D0", gone),
        ("D", gone),
        ("X", gone),
        ("DG", (INVALID, None, 0, 0, -BYTES, false, None)),
        ("L", (LOST, Some(0), 0, 0, 0, true, None)),
        ("LP", (LOST, Some(1), 1, 0, 0, true, lost)),
        ("LD", (LOST, None, 0, 0, -BYTES, true, None)),
    ];
    for (name, want) in rows {
        let Some(mut gpu) = window() else { return };
        let state = match name {
            "L" => "R",
            "LP" => "P",
            "LD" => "D",
            other => other,
        };
        let own = setup(&mut gpu, state);
        let texture = if name == "X" { foreign } else { own };
        if name.starts_with('L') {
            gpu.textures.simulate_device_lost();
        }
        let before = gpu.textures.observe(texture);
        let events = turn(&mut gpu);
        let (revision, damage, live, pending, noted, waits) =
            gpu.textures.observe(texture).since(before);
        let after = label(gpu.textures.status(texture));
        let event = want
            .6
            .map(|status| PlatformEvent::TextureStatus { texture, status });
        assert_eq!(events, Vec::from_iter(event), "{name}");
        let got = (after.as_str(), revision, damage, live, pending, noted);
        let numbers = (want.0, want.1, want.2, want.3, want.4, want.5);
        assert_eq!((got, waits), (numbers, 0), "{name}");
        assert_eq!(turn(&mut gpu), [], "{name}: a second turn");
    }
}

/// T63 (ADR 0013 QĐ-11, S3), các hàng "lượt phát" của `changes/WP-T4.md` mục 2: ba trường texture của `ResourceStats`
/// trước và sau một lượt phát, và mất device đã được ghi nhận chưa. Lượt phát chỉ trả byte chờ khi GPU đã xong submit sau
/// lần huỷ (`DG`), hoặc khi device đã mất (`LD`); `D0` và `D` chưa có submit nào nên byte còn chờ.
#[test]
fn texture_fields_settle_at_the_event_turn() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut other) = window() else { return };
    let foreign = setup(&mut other, "R");
    // (textures, texture_bytes, pending_release_bytes)
    let live = (1, BYTES as u64, 0);
    let waiting = (0, 0, BYTES as u64);
    let none = (0, 0, 0);
    let rows = [
        ("P", live, live, false),
        ("PU", live, live, false),
        ("R", live, live, false),
        ("F", live, live, false),
        ("D0", waiting, waiting, false),
        ("D", waiting, waiting, false),
        ("X", live, live, false),
        ("DG", waiting, none, false),
        ("L", live, live, true),
        ("LP", live, live, true),
        ("LD", waiting, none, true),
    ];
    for (name, before, after, noted) in rows {
        let Some(mut gpu) = window() else { return };
        let state = match name {
            "L" => "R",
            "LP" => "P",
            "LD" => "D",
            other => other,
        };
        let own = setup(&mut gpu, state);
        let texture = if name == "X" { foreign } else { own };
        if name.starts_with('L') {
            gpu.textures.simulate_device_lost();
        }
        assert_eq!(texture_fields(&gpu, name), before, "{name}: before");
        let observed = gpu.textures.observe(texture);
        turn(&mut gpu);
        assert_eq!(texture_fields(&gpu, name), after, "{name}: after");
        assert_eq!(
            gpu.textures.observe(texture).since(observed).4,
            noted,
            "{name}: device loss noted"
        );
    }
}
