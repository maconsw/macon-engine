//! Vẽ một mô hình 3D tự dựng vào một ô của khung 2D, không cửa sổ, rồi ghi PNG (API 3D: Experimental, ADR 0020).
//!
//! `cargo run --example scene3d_headless -- [--software] [--check] [--out <thư mục>]`
//!
//! - Cảnh: nền 2D, một ô 3D (bệ, vòng xuyến, khối lập phương), một dải đỏ 2D đè lên ô và lấn ra ngoài mép trái. Chạy qua `App` bằng thời gian ảo.
//! - `--out <thư mục>`: ghi `scene3d.png`.
//! - `--check`: ảnh phải trùng ảnh dựng trực tiếp bằng `OffscreenRenderer` trên cùng adapter, thấy đủ ba vật, dải đỏ nằm
//!   trên ô và lấn ra ngoài mép trái của nó, và không vật hay ô nào bị bỏ. Sai thì thoát với mã lỗi.
//! - Không có adapter GPU: in `SKIPPED` và thoát 0, trừ khi đặt `MACON_REQUIRE_GPU` (khi đó là lỗi).

use std::path::PathBuf;
use std::time::Duration;

use macon_engine::display_list::{DisplayList, Primitive, RectPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::{Camera3d, MeshData, MeshHandle, Object3d, Scene3dPrimitive};
use macon_engine::headless::{HeadlessConfig, TimeMode, run};
use macon_engine::offscreen::{Image, OffscreenConfig, OffscreenRenderer};
use macon_engine::platform::{App, Context, PlatformEvent};
use macon_engine::{Diagnostics, Error};

#[path = "scene3d_common/mod.rs"]
mod common;

const SIZE: Size = Size::new(400.0, 300.0);
const BACKGROUND: Color = Color::rgb(0.93, 0.94, 0.96);
const CELL: Rect = Rect::new(Point::new(30.0, 20.0), Size::new(340.0, 260.0));
const CELL_BACKGROUND: Color = Color::rgb(0.1, 0.11, 0.16);
/// Dải 2D vẽ sau ô: bắt đầu bên trái ô, kết thúc trong ô.
const BAND: Rect = Rect::new(Point::new(20.0, 40.0), Size::new(60.0, 12.0));
const BAND_COLOR: Color = Color::rgb(0.85, 0.2, 0.25);

/// Tạo lưới của mọi vật. `create` là `create_mesh` của `Context` hoặc của `OffscreenRenderer`.
fn create_meshes(
    mut create: impl FnMut(&MeshData) -> Result<MeshHandle, Error>,
) -> Result<Vec<MeshHandle>, Error> {
    common::model()
        .into_iter()
        .map(|solid| {
            let shape = solid.shape;
            create(&MeshData::new(
                shape.positions,
                shape.normals,
                shape.indices,
            )?)
        })
        .collect()
}

fn scene(meshes: &[MeshHandle]) -> Result<DisplayList, Error> {
    let camera = Camera3d::new(
        [1.6, 1.5, 3.4],
        [0.0, -0.1, 0.0],
        [0.0, 1.0, 0.0],
        0.7,
        0.1,
        50.0,
    )?;
    let objects: Vec<Object3d> = common::model()
        .iter()
        .zip(meshes)
        .map(|(solid, &mesh)| {
            Object3d::new(mesh, solid.color).with_transform(solid.transform.to_cols_array_2d())
        })
        .collect();
    let mut list = DisplayList::new();
    list.push(Primitive::Scene3d(
        Scene3dPrimitive::new(CELL, camera, common::light(), objects)
            .with_background(CELL_BACKGROUND),
    ));
    // Nội dung 2D sau ô nằm trên ô.
    list.push_rect(RectPrimitive::new(BAND, BAND_COLOR));
    Ok(list)
}

/// Vẽ một khung rồi thoát. Kết quả ghi ra ngoài, vì `run` giữ ứng dụng.
struct Viewer<'a> {
    meshes: Vec<MeshHandle>,
    outcome: &'a mut Result<Option<Diagnostics>, Error>,
}

impl Viewer<'_> {
    fn handle(&mut self, event: PlatformEvent, ctx: &mut Context) -> Result<(), Error> {
        match event {
            PlatformEvent::Resized { .. } => {
                self.meshes = create_meshes(|mesh| ctx.create_mesh(mesh))?;
                ctx.request_redraw();
            }
            // Mất GPU thì mọi lưới cũ chết: tạo lại, engine tự xin khung.
            PlatformEvent::GpuRestored => {
                self.meshes = create_meshes(|mesh| ctx.create_mesh(mesh))?;
            }
            PlatformEvent::RedrawRequested => {
                ctx.clear(BACKGROUND);
                ctx.draw(scene(&self.meshes)?);
                // Đọc bộ đếm sau khi khung xong. Một hẹn giờ không thể vượt trần số hẹn.
                let _ = ctx.set_timer_after(Duration::from_millis(16));
            }
            PlatformEvent::Timer(_) => {
                *self.outcome = Ok(Some(ctx.resource_stats().diagnostics));
                ctx.exit();
            }
            _ => {}
        }
        Ok(())
    }
}

impl App for Viewer<'_> {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        if let Err(error) = self.handle(event, ctx) {
            *self.outcome = Err(error);
            ctx.exit();
        }
    }
}

/// Báo lỗi kiểm tra và thoát với mã 1 (không phải lỗi `Error` của engine).
fn fail(message: &str) -> ! {
    eprintln!("FAIL: {message}");
    std::process::exit(1)
}

/// Có pixel nào mang sắc của vật `color` không: tỉ lệ giữa ba kênh tuyến tính không đổi theo độ sáng.
fn shows(image: &Image, color: Color) -> bool {
    let linear = |c: f32| c.powf(2.2);
    let want = [color.r, color.g, color.b].map(linear);
    let top = want.iter().copied().fold(0.0, f32::max);
    image.rgba.as_chunks::<4>().0.iter().any(|p| {
        let have = [p[0], p[1], p[2]].map(|c| linear(f32::from(c) / 255.0));
        let peak = have.iter().copied().fold(0.0, f32::max);
        peak > 0.1 && (0..3).all(|k| (have[k] / peak - want[k] / top).abs() < 0.04)
    })
}

/// Pixel có màu đặc `color` không, lệch tối đa 1/255 mỗi kênh.
fn is_color(image: &Image, (x, y): (u32, u32), color: Color) -> bool {
    let want = [color.r, color.g, color.b, 1.0].map(|c| (c * 255.0).round() as u8);
    let have = image.pixel(x, y);
    (0..4).all(|c| have[c].abs_diff(want[c]) <= 1)
}

/// Dải đỏ phủ trọn chỗ của nó ở cả hai bên mép trái của ô, và ngay trên nó là nền khung rồi nền ô.
fn band_is_over_the_cell(image: &Image) -> bool {
    let (left, top) = (BAND.origin.x as u32, BAND.origin.y as u32);
    let (right, bottom) = (left + BAND.size.width as u32, top + BAND.size.height as u32);
    let edge = CELL.origin.x as u32;
    let filled = (top..bottom).all(|y| (left..right).all(|x| is_color(image, (x, y), BAND_COLOR)));
    left < edge
        && edge < right
        && filled
        && is_color(image, (edge - 1, top - 1), BACKGROUND)
        && is_color(image, (edge, top - 1), CELL_BACKGROUND)
}

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let software = args.iter().any(|a| a == "--software");
    let check = args.iter().any(|a| a == "--check");
    let out: Option<PathBuf> = args
        .iter()
        .position(|a| a == "--out")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);

    let config = HeadlessConfig::new(SIZE)
        .with_time(TimeMode::Virtual)
        .with_duration(Some(Duration::from_secs(1)))
        .with_prefer_software(software);
    let mut images: Vec<Image> = Vec::new();
    let mut outcome = Ok(None);
    let app = Viewer {
        meshes: Vec::new(),
        outcome: &mut outcome,
    };
    match run(config, app, |image| images.push(image.clone())) {
        Ok(()) => {}
        Err(Error::NoAdapter(reason)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            println!("SKIPPED: no GPU adapter ({reason})");
            return Ok(());
        }
        Err(e) => return Err(e),
    }
    let diagnostics = outcome?.unwrap_or_else(|| fail("ứng dụng chưa vẽ xong khung nào"));
    let [image] = &images[..] else {
        fail(&format!("kỳ vọng 1 khung, được {}", images.len()));
    };
    if let Some(dir) = &out {
        std::fs::create_dir_all(dir).map_err(|e| Error::Image(e.to_string()))?;
        let path = dir.join("scene3d.png");
        image.write_png(&path)?;
        println!("đã ghi {}", path.display());
    }
    if check {
        let mut direct =
            OffscreenRenderer::new(OffscreenConfig::new().with_prefer_software(software))?;
        let meshes = create_meshes(|mesh| direct.create_mesh(mesh))?;
        if image != &direct.render(&scene(&meshes)?, SIZE, 1.0, BACKGROUND, None)? {
            fail("ảnh khác ảnh dựng trực tiếp");
        }
        for (i, solid) in common::model().iter().enumerate() {
            if !shows(image, solid.color) {
                fail(&format!("không thấy vật {i}"));
            }
        }
        if !band_is_over_the_cell(image) {
            fail("dải đỏ không nằm trên ô 3D và lấn ra ngoài mép trái của nó");
        }
        let skipped = (diagnostics.mesh_draws_skipped, diagnostics.scenes_skipped);
        if skipped != (0, 0) {
            fail(&format!("bỏ {} vật và {} ô", skipped.0, skipped.1));
        }
        println!("CHECK OK: 3 vật, khớp ảnh dựng trực tiếp");
    }
    Ok(())
}
