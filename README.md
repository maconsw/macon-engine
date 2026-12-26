# macon-engine

A runtime and 2D graphics engine in Rust, built on [wgpu](https://wgpu.rs), [winit](https://github.com/rust-windowing/winit) and [cosmic-text](https://github.com/pop-os/cosmic-text). It provides an event-driven window loop, a headless driver with virtual time, an offscreen renderer that produces RGBA images, and a display list of rectangles, text, images, paths, viewports and clip groups. The engine knows nothing about widgets: `macon-ui` builds on top of it, never the other way around.

What the renderer draws today:

- Rectangles (`RectPrimitive`) with rounded corners (`rounded`) and borders (`bordered`), and text.
- Paths, filled or stroked (`PathPrimitive::fill`, `PathPrimitive::stroke`), added with `DisplayList::push_path`.
- Linear and radial gradients (`LinearGradient`, `RadialGradient` in `graphics::gradient`) on rectangles with `RectPrimitive::with_paint`; paths take them too through `PathPrimitive::with_paint`.
- Images from application textures (`create_texture`, then `ImagePrimitive` and `DisplayList::push_image`). Only PNG decoding is provided.
- Shadows of (rounded) rectangles (`BoxShadow` in `graphics::effect`), computed analytically in the shader with CSS semantics: an outer box shadow with `RectPrimitive::with_shadow` and an inner (inset) shadow with `RectPrimitive::with_inner_shadow`.
- Optional 4x MSAA (`Msaa::X4` in `graphics::msaa`), set with `with_msaa` on `WindowConfig`, `HeadlessConfig` or `OffscreenConfig`. The default is `Msaa::Off`: rectangles, borders, text and shadows are already anti-aliased in the shader, so MSAA is meant for path edges (`Msaa::Auto` uses 4 samples only in passes that draw paths).

## Units

Geometry is in dp (device-independent pixels); the renderer multiplies dp by the scale factor to get physical pixels. Images, textures and damage statistics are in physical pixels.

| What | Unit |
|------|------|
| Display list and primitive geometry: positions and sizes (`Point`, `Size`, `Rect`), corner radii, border and stroke widths, path points, `BoxShadow` offset, sigma and spread | dp |
| Window and headless sizes (`WindowConfig::new`, `HeadlessConfig::new`), the size in `PlatformEvent::Resized`, text measurement | dp |
| Scale factor (`scale_factor` in `PlatformEvent::Resized`, `HeadlessConfig`, `OffscreenRenderer::render`) | physical pixels per dp |
| Rendered images: `ceil(size * scale_factor)` pixels | physical pixels |
| Decoded images and textures (`DecodedImage`, `TextureInfo::width`/`height`, the region of `update_texture`) | physical pixels (texels) |
| Damage statistics (`FrameStats::damage_rects`, `damage_px`, `damage_px_merged`) | physical pixels |

## Status

This tree is version `0.1.0-beta.2`, the second Desktop Beta. The [releases page](https://github.com/maconsw/macon-engine/releases) shows which versions have been released. Read the [release notes and known limits](docs/RELEASE_NOTES.md) first; the [release criteria](docs/RELEASE_ALPHA_BETA.md) are listed separately (both in Vietnamese). The API is not stable and changes without notice. It is **not published to crates.io**, and the crate name has not been checked for availability or trademark conflicts, so nothing here promises a published name.

## Requirements

- Rust stable, 1.101 or newer to build this workspace (`.cargo/config.toml` sets `trim-paths`), with the components in [`rust-toolchain.toml`](rust-toolchain.toml) (rustfmt, clippy); edition 2024.
- A GPU with a Vulkan, DX12 or Metal driver (through wgpu), or a software adapter (WARP on Windows, lavapipe on Linux).
- Linux, headless (as in CI): `mesa-vulkan-drivers`, `libvulkan1`, and fonts such as `fonts-dejavu-core` and `fonts-noto-core`.

Platforms checked as of 2026-12-27, and how far:

- Windows: one Windows 11 machine only (NVIDIA RTX 5060, Vulkan, plus the WARP software adapter). Checked by hand on real windows on 2026-12-23 and 2026-12-24: resizing, including dragging the edge ([#154](https://github.com/maconsw/macon-engine/issues/154), closed), minimizing, closing, DPI 100/125/150/200%, lock and sleep, the Windows Telex input method, clipboard, window title, one physical-key case (Shift+1 with Shift released first), GPU timestamps with the window covered and minimized, and one 8-hour run. With DirectX 12, `texture_window` was checked by hand and 21 examples were driven by a script (no keys, no mouse). **Not** checked: a real surface or device loss, turning the input method off during composition, and some system-menu cases ([#116](https://github.com/maconsw/macon-engine/issues/116)). These checks ran on development builds before `0.1.0-beta.1`; the hand checks and the 8-hour run have **not** been repeated on this version.
- Linux: CI (lavapipe, headless and offscreen paths) and one 90-second window run on a virtual display (Xvfb). No window has been opened on a physical display.
- macOS: **not** checked.
- Intel and AMD GPUs: **not** checked on Windows (no hardware was available). On Linux, without a window: the test suite passed on an AMD Radeon RX 580 (Mesa, Vulkan) at commit `cbff781d`, without the two real out-of-memory tests, and one short test run used an Intel integrated GPU.

Opening a real window is not exercised in CI.

## Use it from git

```toml
[dependencies]
macon-engine = { git = "https://github.com/maconsw/macon-engine", rev = "<commit>" }
```

Pin a `rev`: the API is still moving.

## Quick start

A window application. Events arrive in `App::event`; drawing happens only on `RedrawRequested`. `PlatformEvent` is `#[non_exhaustive]`, so a `match` needs a `_` arm.

```rust
use macon_engine::display_list::{DisplayList, RectPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::platform::{self, App, Context, PlatformEvent, WindowConfig};

struct Hello;

impl App for Hello {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::CloseRequested => ctx.exit(),
            PlatformEvent::Resized { .. } => ctx.request_redraw(),
            PlatformEvent::RedrawRequested => {
                let mut list = DisplayList::new();
                list.push_rect(
                    RectPrimitive::new(
                        Rect::new(Point::new(20.0, 20.0), Size::new(200.0, 120.0)),
                        Color::rgb(0.2, 0.5, 0.9),
                    )
                    .rounded(12.0),
                );
                ctx.draw(list);
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), macon_engine::Error> {
    platform::run(
        WindowConfig::new("Hello", Size::new(640.0, 360.0)),
        Hello,
    )
}
```

The same kind of `App` runs without a window under `headless::run`, here with virtual time. A GPU adapter is needed only if the app draws: the renderer is created lazily at the first frame that draws, and a machine without an adapter returns `Error::NoAdapter` at that point. System fonts are needed up front: `headless::run` returns `Error::Font` at startup on a machine with no system fonts, even if the app never draws.

```rust
use std::time::Duration;

use macon_engine::Error;
use macon_engine::display_list::{DisplayList, RectPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::headless::{self, HeadlessConfig, TimeMode};
use macon_engine::platform::{App, Context, PlatformEvent};

struct Still;

impl App for Still {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::Resized { .. } => ctx.request_redraw(),
            PlatformEvent::RedrawRequested => {
                let mut list = DisplayList::new();
                list.push_rect(RectPrimitive::new(
                    Rect::new(Point::new(8.0, 8.0), Size::new(40.0, 20.0)),
                    Color::rgb(1.0, 0.0, 0.0),
                ));
                ctx.draw(list);
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), Error> {
    let config = HeadlessConfig::new(Size::new(96.0, 48.0))
        .with_time(TimeMode::Virtual)
        .with_duration(Some(Duration::from_millis(100)));
    let mut frames = 0;
    match headless::run(config, Still, |_image| frames += 1) {
        Err(Error::NoAdapter(reason)) => println!("SKIPPED: no GPU adapter ({reason})"),
        other => other?,
    }
    println!("{frames} frames");
    Ok(())
}
```

Run the headless example that CI runs (software adapter, compares each frame with a directly rendered image):

```sh
cargo run -p macon-engine --example runtime_headless -- --software --check
```

Before you build on it, read the known limits in [`docs/RELEASE_NOTES.md`](docs/RELEASE_NOTES.md) (in Vietnamese): among others, there is no accessibility tree, 3D and the web are experimental, and AMD and Intel GPUs have not been tried on Windows.

## Documentation

- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md): architecture overview, a good first read (layers, the path of one frame from the app to the GPU, resource lifetimes, module boundaries, feature status). The text is in Vietnamese.
- [`docs/SDK.md`](docs/SDK.md): how to use the engine (event loop, display list, headless and offscreen rendering, text, resource budgets, errors, known limits). The text is in Vietnamese.
- [`docs/CODEMAP.md`](docs/CODEMAP.md): generated module map. The text is in Vietnamese.
- API reference: `cargo doc -p macon-engine --no-deps --open`.

## Development

The commands of the CI jobs `check` and `boundaries` (see [`.github/workflows/ci.yml`](.github/workflows/ci.yml)):

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo check --workspace --locked
cargo test --workspace --locked
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
python -m unittest discover -s tools -p "test_*.py"
python tools/check_boundaries.py
python tools/generate_codemap.py --check
```

CI also runs a `cargo-deny` job (dependency advisories and licenses, configured in [`deny.toml`](deny.toml)) and a GPU job (`gpu`) that runs the GPU integration tests and the headless example with `MACON_REQUIRE_GPU=1` on Linux (lavapipe) and on Windows (WARP, D3D12); these are not part of the list above.

GPU tests skip with `SKIPPED` when no adapter is found; set `MACON_REQUIRE_GPU=1` to make that an error. Do not run several GPU test processes at the same time (see [`docs/research/gpu-concurrency.md`](docs/research/gpu-concurrency.md)).

## License

Licensed under either of

- Apache License, Version 2.0 ([`LICENSE-APACHE`](LICENSE-APACHE))
- MIT license ([`LICENSE-MIT`](LICENSE-MIT))

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
