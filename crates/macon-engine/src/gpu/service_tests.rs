//! T30 của `changes/WP-T3.md`: ma trận trạng thái × lời gọi, qua `Context::service` xuống `Gpu` của cửa sổ.

use super::context::Gpu;
use super::textures::{Fault, FaultPoint, arm_fault};
use super::window_texture_tests::{frame, gpu_done, image, window};
use crate::error::Error;
use crate::graphics::texture::{TextureHandle, TextureStatus};
use crate::runtime::resources::ResourceService;
use crate::runtime::resources::tests::with_context;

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
