//! Xem một mô hình `.glb` trong cửa sổ: xoay, dời, phóng, bấm chọn vật (API 3D: Experimental, ADR 0020).
//!
//! `cargo run --release --example model_viewer -- [tệp.glb] [--msaa auto|off] [--check [--software]]`
//!
//! - Không có tệp: xem mô hình tự dựng. Bộ đọc `.glb` (`glb.rs`) thuộc ví dụ này, không thuộc engine.
//! - Kéo nút trái: xoay. Kéo nút khác: dời. Con lăn: phóng. Bấm nút trái: chọn vật. `R`: nhìn lại từ đầu. Esc: thoát.
//! - Đứng yên thì không vẽ khung nào (`RedrawMode::OnDemand`).
//! - `--check`: không mở cửa sổ; chạy cùng ứng dụng bằng kịch bản chuột, có một lần mất GPU, và kiểm từng khung.

use std::rc::Rc;
use std::time::Duration;

use glam::Mat4;
use macon_engine::display_list::{DisplayList, Primitive, TextPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::msaa::Msaa;
use macon_engine::graphics::{
    Camera3d, MeshData, MeshHandle, MeshStatus, Object3d, Scene3dPrimitive,
};
use macon_engine::headless::{HeadlessConfig, HeadlessRunner, InputScript, TimeMode};
use macon_engine::input::{ButtonState, Key, NamedKey, PointerButton, ScrollDelta};
use macon_engine::platform::{self, App, Context, PlatformEvent, WindowConfig};
use macon_engine::text::TextStyle;
use macon_engine::{Diagnostics, Error};

#[path = "../scene3d_common/mod.rs"]
mod common;
#[path = "mod.rs"]
mod viewer;

use viewer::orbit::{Orbit, View};
use viewer::pick::{self, Hit, Object};
use viewer::redraw::Redraw;

const WINDOW: Size = Size::new(960.0, 640.0);
const BACKGROUND: Color = Color::rgb(0.1, 0.11, 0.16);
const HELP: &str =
    "Kéo trái: xoay   Kéo phải: dời   Con lăn: phóng   Bấm: chọn   R: nhìn lại   Esc: thoát";
/// Con trỏ đi quá chừng này (dp) giữa lúc nhấn và nhả thì là kéo, không phải bấm.
const CLICK_SLOP: f32 = 4.0;
/// Radian mỗi dp khi kéo xoay.
const TURN: f32 = 0.01;

/// Lưới để chọn vật, và dữ liệu để tạo lưới trên GPU (tạo lại sau khi mất GPU).
struct Shape {
    pick: pick::Mesh,
    data: MeshData,
}

struct Part {
    /// Chỉ số trong `Model::shapes`.
    shape: usize,
    transform: Mat4,
    color: Color,
}

struct Model {
    shapes: Vec<Shape>,
    parts: Vec<Part>,
}

impl Model {
    fn built_in() -> Result<Self, String> {
        let (mut shapes, mut parts) = (Vec::new(), Vec::new());
        for solid in common::model() {
            let shape = solid.shape;
            parts.push(Part {
                shape: shapes.len(),
                transform: solid.transform,
                color: solid.color,
            });
            shapes.push(Shape {
                pick: pick::Mesh::new(shape.positions.clone(), shape.indices.clone())
                    .ok_or("lưới rỗng")?,
                data: MeshData::new(shape.positions, shape.normals, shape.indices)
                    .map_err(|e| e.to_string())?,
            });
        }
        Ok(Self { shapes, parts })
    }

    fn open(path: &str) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("không đọc được {path}: {e}"))?;
        let loaded = viewer::glb::load(&bytes).map_err(|e| format!("{path}: {e}"))?;
        let (mut shapes, mut parts) = (Vec::new(), Vec::new());
        // Nhiều vật dùng chung một lưới thì chỉ tạo lưới đó một lần.
        let mut known = std::collections::HashMap::new();
        for part in loaded {
            let shape = match known.get(&Rc::as_ptr(&part.shape)) {
                Some(&index) => index,
                None => {
                    let from = &part.shape;
                    shapes.push(Shape {
                        pick: pick::Mesh::new(from.positions.clone(), from.indices.clone())
                            .ok_or("lưới rỗng")?,
                        data: from.data.clone(),
                    });
                    known.insert(Rc::as_ptr(&part.shape), shapes.len() - 1);
                    shapes.len() - 1
                }
            };
            let [r, g, b, _] = part.base_color.map(linear_to_srgb);
            parts.push(Part {
                shape,
                transform: part.transform,
                color: Color::rgb(r, g, b),
            });
        }
        Ok(Self { shapes, parts })
    }

    /// Các vật theo thứ tự vẽ, cho phép chọn vật.
    fn objects(&self) -> Vec<Object<'_>> {
        self.parts
            .iter()
            .map(|part| Object {
                mesh: &self.shapes[part.shape].pick,
                transform: part.transform.to_cols_array_2d(),
            })
            .collect()
    }
}

/// `Color` của engine mang giá trị sRGB, còn màu trong glTF là tuyến tính.
fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Mọi thứ quyết hình đang thấy.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Shown {
    view: View,
    size: (u32, u32),
    picked: Option<usize>,
}

struct Drag {
    button: PointerButton,
    from: Point,
    moved: bool,
}

struct Viewer {
    model: Model,
    /// Một lưới GPU cho mỗi `Model::shapes`, cùng thứ tự.
    meshes: Vec<MeshHandle>,
    orbit: Option<Orbit>,
    size: Size,
    scale: f32,
    pointer: Point,
    drag: Option<Drag>,
    picked: Option<usize>,
    redraw: Redraw<Shown>,
}

impl Viewer {
    fn new(model: Model) -> Self {
        Self {
            model,
            meshes: Vec::new(),
            orbit: None,
            size: Size::new(0.0, 0.0),
            scale: 1.0,
            pointer: Point::new(0.0, 0.0),
            drag: None,
            picked: None,
            redraw: Redraw::new(),
        }
    }

    /// Cỡ ô 3D (cả cửa sổ), pixel vật lý.
    fn pixels(&self) -> (u32, u32) {
        let px = |dp: f32| (dp * self.scale).round() as u32;
        (px(self.size.width), px(self.size.height))
    }

    /// Đặt camera nhìn cả mô hình.
    fn fit(&mut self) -> Result<(), Error> {
        let size = self.pixels();
        let orbit =
            pick::scene_bounds(&self.model.objects()).and_then(|bounds| Orbit::fit(bounds, size));
        self.orbit =
            Some(orbit.ok_or_else(|| {
                Error::InvalidScene("mô hình quá lớn hoặc quá xa gốc toạ độ".into())
            })?);
        Ok(())
    }

    /// Tạo mọi lưới trên GPU. Lưới tạo trước lúc mất GPU đã chết, không cần huỷ.
    fn create_meshes(&mut self, ctx: &mut Context) -> Result<(), Error> {
        self.meshes.clear();
        for shape in &self.model.shapes {
            let mesh = ctx.create_mesh(&shape.data)?;
            // Lưới hỏng chỉ làm vật bị bỏ khi vẽ, nên phải tự báo.
            if let MeshStatus::Failed(why) = ctx.mesh_status(mesh)? {
                eprintln!("một lưới không tạo được: {why:?}");
            }
            self.meshes.push(mesh);
        }
        Ok(())
    }

    fn shown(&self) -> Option<Shown> {
        Some(Shown {
            view: self.orbit.as_ref()?.view(),
            size: self.pixels(),
            picked: self.picked,
        })
    }

    fn hit(&self, at: Point) -> Option<Hit> {
        let (x, y) = (
            f64::from(at.x) * f64::from(self.scale),
            f64::from(at.y) * f64::from(self.scale),
        );
        let ray = self.orbit.as_ref()?.view().ray(x, y, self.pixels())?;
        pick::pick(&self.model.objects(), &ray)
    }

    fn drag_to(&mut self, position: Point) {
        let (dx, dy) = (position.x - self.pointer.x, position.y - self.pointer.y);
        self.pointer = position;
        let height = self.pixels().1;
        let (Some(drag), Some(orbit)) = (&mut self.drag, &mut self.orbit) else {
            return;
        };
        if !drag.moved {
            let away = (position.x - drag.from.x).hypot(position.y - drag.from.y);
            if away <= CLICK_SLOP {
                return;
            }
            drag.moved = true;
        }
        if drag.button == PointerButton::Primary {
            // Vật quay theo tay: mắt đi ngược chiều kéo ngang, và lên cao khi kéo xuống.
            orbit.rotate(-dx * TURN, dy * TURN);
        } else {
            orbit.pan(dx * self.scale, dy * self.scale, height);
        }
    }

    fn click(&mut self, at: Point) {
        let hit = self.hit(at);
        self.picked = hit.map(|hit| hit.object);
        match hit {
            Some(hit) => println!(
                "chọn vật {}: tam giác {}, cách mắt {:.3}, tại ({:.3}, {:.3}, {:.3})",
                hit.object, hit.triangle, hit.distance, hit.point.x, hit.point.y, hit.point.z
            ),
            None => println!("không chọn vật nào"),
        }
    }

    fn scene(&self, view: &View) -> Result<DisplayList, Error> {
        let camera = Camera3d::new(
            view.eye,
            view.target,
            view.up,
            view.fov_y,
            view.near,
            view.far,
        )?;
        let objects: Vec<Object3d> = (self.model.parts.iter().enumerate())
            .map(|(i, part)| {
                let color = if self.picked == Some(i) {
                    Color::rgb(1.0, 0.85, 0.2)
                } else {
                    part.color
                };
                Object3d::new(self.meshes[part.shape], color)
                    .with_transform(part.transform.to_cols_array_2d())
            })
            .collect();
        let cell = Rect::new(Point::new(0.0, 0.0), self.size);
        let mut list = DisplayList::new();
        list.push(Primitive::Scene3d(
            Scene3dPrimitive::new(cell, camera, common::light(), objects)
                .with_background(BACKGROUND),
        ));
        list.push_text(TextPrimitive::new(
            Point::new(12.0, 10.0),
            HELP,
            Color::rgb(0.75, 0.78, 0.85),
            TextStyle::new(14.0),
        ));
        Ok(list)
    }

    fn handle(&mut self, event: PlatformEvent, ctx: &mut Context) -> Result<(), Error> {
        match event {
            PlatformEvent::CloseRequested
            | PlatformEvent::Key {
                key: Key::Named(NamedKey::Escape),
                ..
            } => ctx.exit(),
            PlatformEvent::Key {
                key: Key::Character(key),
                state: ButtonState::Pressed,
                ..
            } if key.eq_ignore_ascii_case("r") => self.fit()?,
            PlatformEvent::Resized { size, scale_factor } => {
                (self.size, self.scale) = (size, scale_factor);
                if self.orbit.is_none() {
                    self.create_meshes(ctx)?;
                    self.fit()?;
                }
            }
            PlatformEvent::GpuRestored => {
                self.create_meshes(ctx)?;
                self.redraw.invalidate();
            }
            PlatformEvent::PointerMoved { position } => self.drag_to(position),
            PlatformEvent::PointerButton {
                button,
                state: ButtonState::Pressed,
                position,
            } if self.drag.is_none() => {
                self.pointer = position;
                self.drag = Some(Drag {
                    button,
                    from: position,
                    moved: false,
                });
            }
            PlatformEvent::PointerButton {
                button,
                state: ButtonState::Released,
                position,
            } if self.drag.as_ref().is_some_and(|drag| drag.button == button) => {
                let moved = self.drag.take().is_some_and(|drag| drag.moved);
                if !moved && button == PointerButton::Primary {
                    self.click(position);
                }
            }
            // Nhả nút ở cửa sổ khác thì không có sự kiện nhả.
            PlatformEvent::FocusChanged(false) => self.drag = None,
            PlatformEvent::Scroll { delta, .. } => {
                if let Some(orbit) = &mut self.orbit {
                    orbit.zoom(match delta {
                        ScrollDelta::Lines { y, .. } => (-0.15 * y).exp(),
                        ScrollDelta::Points { y, .. } => (-0.003 * y).exp(),
                    });
                }
            }
            PlatformEvent::RedrawRequested => {
                if let Some(shown) = self.shown() {
                    ctx.clear(BACKGROUND);
                    ctx.draw(self.scene(&shown.view)?);
                    self.redraw.drawn(shown);
                }
                return Ok(());
            }
            _ => {}
        }
        if let Some(shown) = self.shown()
            && self.redraw.wants_frame(&shown)
        {
            ctx.request_redraw();
        }
        Ok(())
    }
}

impl App for Viewer {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        if let Err(error) = self.handle(event, ctx) {
            eprintln!("dừng: {error}");
            std::process::exit(1);
        }
    }
}

/// `Viewer` chạy theo kịch bản, chép lại bộ đếm sau mỗi sự kiện.
struct Scripted<'a> {
    viewer: Viewer,
    diagnostics: &'a mut Diagnostics,
}

impl App for Scripted<'_> {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        *self.diagnostics = ctx.resource_stats().diagnostics;
        self.viewer.event(event, ctx);
    }
}

/// Các bước cách nhau 100 ms: mỗi bước đổi hình thì có đúng một khung mới, đứng yên thì không.
fn check(model: Model, msaa: Msaa, software: bool) -> Result<(), Error> {
    let at = Duration::from_millis;
    let centre = Point::new(WINDOW.width * 0.5, WINDOW.height * 0.5);
    let button = |button, state, position| PlatformEvent::PointerButton {
        button,
        state,
        position,
    };
    let (down, up) = (ButtonState::Pressed, ButtonState::Released);
    let (left, right) = (PointerButton::Primary, PointerButton::Secondary);
    let aside = Point::new(centre.x + 60.0, centre.y + 25.0);
    let moved = |position| PlatformEvent::PointerMoved { position };
    let script = InputScript::new()
        // Khung 1 là lúc mở. Rê chuột không kéo: không khung nào.
        .with(at(100), moved(centre))?
        // Khung 2: bấm chọn vật ở giữa.
        .with(at(200), button(left, down, centre))?
        .with(at(210), button(left, up, centre))?
        // Khung 3: xoay.
        .with(at(300), button(left, down, centre))?
        .with(at(310), moved(aside))?
        .with(at(320), button(left, up, aside))?
        // Khung 4: dời.
        .with(at(400), button(right, down, aside))?
        .with(at(410), moved(centre))?
        .with(at(420), button(right, up, centre))?
        // Khung 5: phóng.
        .with(
            at(500),
            PlatformEvent::Scroll {
                delta: ScrollDelta::Lines { x: 0.0, y: 2.0 },
                position: centre,
            },
        )?
        // Khung 6: mất GPU, lưới được tạo lại, hình như khung 5.
        .with_gpu_loss(at(600))?;
    let config = HeadlessConfig::new(WINDOW)
        .with_time(TimeMode::Virtual)
        .with_duration(Some(Duration::from_secs(5)))
        .with_prefer_software(software)
        .with_msaa(msaa);
    let (mut images, mut diagnostics) = (Vec::new(), Diagnostics::default());
    let app = Scripted {
        viewer: Viewer::new(model),
        diagnostics: &mut diagnostics,
    };
    HeadlessRunner::new(config)
        .with_script(script)
        .run(app, |image| images.push(image.clone()))?;
    let fail = |why: String| -> ! {
        eprintln!("FAIL: {why}");
        std::process::exit(1)
    };
    if images.len() != 6 {
        fail(format!("kỳ vọng 6 khung, được {}", images.len()));
    }
    for (i, pair) in images.windows(2).enumerate() {
        let same = pair[0] == pair[1];
        if same != (i == 4) {
            fail(format!("khung {} và {}: giống nhau = {same}", i + 1, i + 2));
        }
    }
    let skipped = (diagnostics.mesh_draws_skipped, diagnostics.scenes_skipped);
    if skipped != (0, 0) {
        fail(format!("bỏ {} vật và {} ô", skipped.0, skipped.1));
    }
    println!("CHECK OK: 6 khung (chọn, xoay, dời, phóng, mất GPU)");
    Ok(())
}

fn usage(problem: &str) -> ! {
    eprintln!(
        "{problem}\ncách dùng: model_viewer [tệp.glb] [--msaa auto|off] [--check [--software]]"
    );
    std::process::exit(2)
}

fn main() -> Result<(), Error> {
    let (mut file, mut msaa, mut run_check, mut software) = (None, Msaa::Auto, false, false);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--msaa" => match args.next().as_deref() {
                Some("auto") => msaa = Msaa::Auto,
                Some("off") => msaa = Msaa::Off,
                _ => usage("--msaa nhận auto hoặc off"),
            },
            "--check" => run_check = true,
            "--software" => software = true,
            other if other.starts_with('-') || file.is_some() => {
                usage(&format!("đối số lạ: {other}"))
            }
            _ => file = Some(arg),
        }
    }
    let model = match &file {
        Some(path) => Model::open(path),
        None => Model::built_in(),
    }
    .unwrap_or_else(|why| {
        eprintln!("{why}");
        std::process::exit(1)
    });
    println!("{} vật, {} lưới", model.parts.len(), model.shapes.len());
    let result = if run_check {
        check(model, msaa, software)
    } else {
        let config = WindowConfig::new("Macon model viewer", WINDOW).with_msaa(msaa);
        platform::run(config, Viewer::new(model))
    };
    match result {
        Err(Error::NoAdapter(reason)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            println!("SKIPPED: no GPU adapter ({reason})");
            Ok(())
        }
        Err(Error::Unsupported(reason)) if msaa != Msaa::Off => {
            eprintln!("không vẽ được 4 mẫu ({reason}); chạy lại với --msaa off");
            std::process::exit(1)
        }
        other => other,
    }
}
