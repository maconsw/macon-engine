<!--
DRAFT, 2026-12-26. Not released, no version number has been changed.
Covers v0.1.0-beta.1 (e64c296a) to main 6bb8ade7, plus work that is NOT on main yet, marked [pending #N]:
  #379 at aef04b39, #487 at f60b5948, #498 at 3124381b, and the fix for issue #506 (no pull request yet).
Before publishing: finish the "For maintainers" section at the end, then delete it and this comment.
-->

# Macon Engine `0.1.0-beta.2`: Desktop Beta

The second beta for desktop applications, checked mostly on Windows 11. The API is not frozen. Source only: use the git tag; the crate is not on crates.io.

- **Upgrading from `0.1.0-beta.1`:** no public item was removed or renamed, and no signature changed. Read "Behaviour changes" first.
- **Everything under "New" that adds API is Experimental** and may change in a later release.
- How to use the engine: `docs/SDK.md` (in Vietnamese). Statements such as "not tried" are as of 2026-12-26.

## Breaking API changes

None found between `v0.1.0-beta.1` and `main`, or in the pending pull requests.

The release adds variants to `Primitive`, `PlatformEvent`, `ClipboardError` and `Error`, and fields to `WindowConfig`, `StrokeStyle` and `Diagnostics`. All of these were already `#[non_exhaustive]`, so code that compiles against beta.1 should still compile.

## Behaviour changes

These need no code change to compile, but can change what an application sees.

- **File drops arrive without opting in.** On Windows, X11 and macOS a window now receives `FilesHovered`, `FilesDropped` and `FilesHoverCancelled`. An application that does not handle them can ignore them in its `_` arm.
- **COLR v1 colour emoji are drawn** instead of left blank. Images that contain them change, and they no longer count in `Diagnostics::glyphs_unsupported`. They use the colour glyph atlas (4 MiB of GPU memory) and, when that atlas is full, up to 16 MiB of CPU cache.
- **Some CFF and CFF2 glyphs are now left blank** and counted in `Diagnostics::glyphs_unsupported`: glyphs that demand too much work, and every glyph of a font whose only outlines are in an unreadable CFF table. Ordinary fonts are not affected. The old behaviour cannot be restored.
- **Filled paths that merge several adjoining shapes** can look different along shared edges, because holes there are closed. Their mesh can have up to about 4 times as many vertices, which count towards `ResourceBudget`.
- **Web: an application stops by itself** 5 to 10 seconds after its canvas is removed from the page. A canvas that is only hidden keeps running. `data-macon-state` has a new value, `stopped`.
- **Web [pending #498]:** creating or updating a resource never waits for the GPU. When only the bytes of destroyed resources would make room, the call returns `Error::Budget`, where beta.1 returned `Error::Device`. Draw a frame, then try again in a later event.
- **New dependency:** applications now also build the `glam` crate. None of its types appear in the public API.

## New

### 2D maps: quad groups and a camera (Experimental)

- `graphics::quads` keeps a group of rotated, coloured rectangles on the GPU: `create_quads`, `update_quads`, `set_quad_colors` and `destroy_quads` on `Context` and `OffscreenRenderer`, drawn with `DisplayList::push_quads`.
- `Camera2d` pans, zooms and rotates. Moving it uploads 256 bytes per draw, whatever the size of the group; a new colour uploads 4 bytes per quad.
- `with_seamless` hides the background between opaque quads that share an edge, `with_min_size` keeps small shapes visible when zoomed out, and `with_outline` draws an outline inside each quad. All three are off by default.
- **[pending #487]** `set_quad_edges` with `QuadEdges` chooses which edges of each quad get the outline, so a building made of several quads shows no lines inside. It costs 4 bytes per quad, only in groups that use it.
- Groups that could not be drawn are counted in `Diagnostics::quad_groups_skipped`. Example: `map_quads`.

### 3D scenes inside a 2D frame (Experimental)

- `Primitive::Scene3d` draws triangle meshes in one cell of the frame, with `MeshData`, `Camera3d`, `Light3d` and `Object3d` in `macon_engine::graphics`, and `create_mesh`, `destroy_mesh` and `mesh_status` on `Context` and `OffscreenRenderer`.
- One colour per object and one directional light. Edges are smooth only with `Msaa::X4` or `Msaa::Auto`.
- There are no textures on meshes, shadows, transparent objects or skeletal animation, and the engine does not read model files. The `model_viewer` example has its own `.glb` loader.
- New `Error::InvalidScene`, `Diagnostics::scenes_skipped` and `Diagnostics::mesh_draws_skipped`. Examples: `scene3d_headless`, `model_viewer`.

### Paths and text

- Dashed strokes (Experimental): `graphics::path::Dash` with `StrokeStyle::with_dash`. Lengths are in dp along the path. Each new offset builds a new mesh, and one path can have at most 16,384 dashes.
- COLR v1 colour emoji, as in the COLRv1 build of Noto Color Emoji. No API change.

### Input and desktop integration (Experimental)

- Two-finger pinch: `WindowConfig::with_pinch(true)` turns on `PlatformEvent::Pinch` on Windows, Android, iOS and the web. In a browser, `Ctrl` + wheel then arrives as a pinch too.
- File drop: `FilesHovered`, `FilesDropped` and `FilesHoverCancelled`, one event per stage however many files there are. The drop position is not reported.
- Files copied in a file manager: `Context::request_clipboard_files()`, answered by `PlatformEvent::ClipboardFiles`.
- `WindowConfig::with_app_id(id)` sets the Wayland `app_id` and the X11 `WM_CLASS`, so that the desktop finds the right `.desktop` file.

### Web (Experimental)

- `platform::stop_on_canvas(canvas_id)` stops the application, removes its listeners and destroys the GPU device. Wait for `data-macon-state="stopped"` before calling `run_on_canvas` again.
- The `web_map` example can remove and reopen the map, and loads a font for its labels.

## Fixed

- Several `TextSystem`s drawn in turn through one `OffscreenRenderer` no longer show each other's glyphs or leave them blank. This was a known limit of beta.1 (#475).
- A filled path that merges many adjoining shapes is no longer dropped as a whole (#462). A grid of 5,000 rotated quads in one path is drawn.
- Merged shapes whose shared corners were computed separately no longer leave holes or lose a whole shape (#474).
- A CFF font built to make drawing very slow no longer hangs the application on the known routes (#466). Still load fonts only from sources you trust.
- Web: each scroll event keeps its own pointer position when several arrive at once (#471).
- **[pending #487]** A wall of about 2,000 or more staggered bricks in one path is drawn instead of dropped (#482). Tested with up to 5,000.
- **[pending #487]** Web: starting again too early gives an error that says to wait for `stopped`.
- **[pending #498]** Web: creating or writing textures, quad groups and meshes no longer fails with `Error::Device` when the engine would have to wait for the GPU (#490).
- **[pending #498]** Web: destroying textures, quad groups and meshes frees their GPU memory without waiting for garbage collection (#491).
- **[pending #506]** With `ProfileLevel::GpuTimings` on a GPU that supports timestamps, a frame with a 3D cell panics on current `main`. Beta.1 has no public 3D API and is not affected. **Do not release beta.2 without this fix;** if it is left out, move this item to the known limits.

**Internal [pending #379]:** the renderer learns to draw layers with their own target. Applications cannot create layers yet, so there is no new feature. In a comparison on a software renderer, all 170 images of frames without layers were identical byte for byte.

## Known limits

The limits listed for `v0.1.0-beta.1` still apply, except for the text system mix-up fixed above and the features listed under "New". The most important ones:

- **AMD and Intel GPUs have not been tried on Windows.** All real-window runs on Windows used one machine with an NVIDIA RTX 5060.
- **Memory grows by about 4 MiB per hour** when drawing continuously at 60 frames per second on Windows with Vulkan and NVIDIA (#283).
- **Losing the GPU can leak memory** or, rarely, end the process. Recovery has only been checked by simulation (#311).
- **No accessibility tree:** screen readers cannot read Macon applications (#293).
- **macOS and iOS have never been run;** Android has run on one phone (#296).
- Windows redraw everything in every frame (#444). There are no blur or layer effects.

New in this list, or found since beta.1 (most of them by reading the code):

- **Timers:** when two timers are due together in a window, cancelling the second while handling the first does not work; it still fires (#502).
- **Very large glyphs:** a glyph larger than the glyph atlas makes `OffscreenRenderer::render` fail. In a window it makes every frame rebuild the atlas (#503).
- **After a GPU error:** if the GPU reports an error while the pipeline for 3D, paths, gradients, shadows, images or rounded clips is being created, later frames that use it can keep failing until the GPU is created again (#493).
- **3D with many objects:** each object is a separate draw, so 10,000 objects take about 5 ms per frame (#488).
- **Quad groups:** changing the colours of a very large group uses CPU memory that the budget does not count (#494). An edge shared only in part still shows an outline; split the quad there [pending #487].
- **Merged paths:** the 5,000-brick wall is close to the work limit of one path. A refused path can cost up to three times that limit in the frame where it is first drawn [pending #487].
- **Emoji:** SVG emoji stay blank. So do COLR v1 glyphs that are larger than 1,024 pixels or too complex; the heaviest Noto emoji go blank from about 400 pixels.
- **File drop** does not work on Wayland, the web or mobile. On X11 the event that ends a drag can be missing.
- **Clipboard files:** on X11 the call can block for about 4 seconds when the other application does not answer. Images on the clipboard are not supported.
- **Web: failed creation is not reported by the call.** `create_quads` returns `Ok`, a texture becomes `Ready` and a mesh stays `Pending` even if the GPU refused it. The error appears in a later frame and does not name the resource (#492).
- **Web: some memory still waits for garbage collection:** the buffer created for each 3D draw (#499) and internal buffers that the engine replaces as they grow.

## Not measured or not tried

| Area | State |
|---|---|
| Quad groups | Tried on one Windows machine (RTX 5060), on the desktop and in Edge: 100,000 quads took 0.2 to 0.4 ms of CPU per frame on the web and about 0.1 ms of GPU on the desktop. Not tried in Chrome, on integrated GPUs or on phones. Minimum size, outlines and outline edges have run on software renderers only and have not been timed |
| 3D | Timed on an RTX 5060 (Vulkan, 1920 x 1080, 4 samples): median 0.74 ms for 1,000 objects and 5.13 ms for 10,000. The image, memory use and a real window have not been checked on a real GPU. The effect on 2D frame time has not been measured. On the web it has only been compiled |
| Dashed strokes, merged paths | Software renderers only; mesh building has not been timed properly |
| Pinch | Unit tests, and simulated touches in Edge. Not tried on a touch screen or touchpad |
| File drop, clipboard files, app id | Unit tests only; no real drag, file manager or Linux desktop |
| Removing the web view | Tried in headless Edge on an RTX 5060: after 20 rounds nothing was left behind. In rounds without a pause, the browser's GPU process grew by 22 to 59 MB and returned below its starting level within a minute. Not tried in Chrome or in a normal Edge window |
| Web memory and GPU waits [pending #498] | Emulated on a software renderer. Not opened in a browser; real memory use has not been measured |
| Layers [pending #379] | The registered timing runs on the final code have not finished, and no real GPU has been tried |
| AMD on Linux | The test suite passed on a Radeon RX 580 (Mesa, Vulkan) at `cbff781d`, without the two real out-of-memory tests. No window and no timing |
| Hand checks on Windows and the 8-hour window run | Not repeated on this version (#116). The last 8-hour run passed on 2026-12-24, before beta.1 |

---

## For maintainers (delete before publishing)

### Before the version is changed

1. Merge or drop #379, #487 and #498. For anything dropped, delete the items with its mark; for anything merged, remove the mark and read the text against the final code.
2. Fix #506 and merge the fix, with a test that does not run in the engine's own unit-test build: those builds use a different array size and cannot show the panic.
3. #379 merges only after its registered timing runs pass (#241).
4. Move these notes to `docs/RELEASE_NOTES.md`. The release command publishes that file from the tag. **Decide the language:** the file is in Vietnamese today.
5. Run the hand checks of #116 and the 8-hour run on the frozen commit, or keep the last row of the table above.

### Files to change for the version

| File | Change |
|---|---|
| `Cargo.toml` | `version` under `[workspace.package]` |
| `Cargo.lock` | The `macon-engine` entry; every CI command uses `--locked` |
| `README.md` | "Status": the version. Known-limits paragraph: "3D is experimental and not part of beta.1". Two places say the notes are in Vietnamese. Platform list: add the AMD run on Linux |
| `CLAUDE.md` | The version in section 1 |
| `crates/macon-engine/src/lib.rs` | The status paragraph in `//!`: it still says that beta.1 is being prepared and has not been released |
| `docs/SDK.md` | The version in the opening line |
| `docs/RELEASE_NOTES.md` | The title, the upgrade line, and the "not in beta.1" and "next version" remarks. The "Chưa phát hành (sau beta.1)" section becomes the beta.2 section |
| `docs/RELEASE_ALPHA_BETA.md` | The title and introduction, a beta.2 row in section 0, the current version in section 2, and the branch, tag and commands in section 4. Package size and `cargo deny` results must be measured again |
| `docs/CODEMAP.md`, `docs/CODEMAP.json` | Never by hand: run `python tools/generate_codemap.py`, then `--check`, after editing `lib.rs` |

Leave these as they are: mentions of the `v0.1.0-alpha.1` and `v0.1.0-beta.1` tags in migration notes, `docs/adr/` and `changes/`, which are history. `publish = false` stays.

### Statements in the current docs that are out of date

- `docs/RELEASE_NOTES.md` and `docs/SDK.md` say that removing the web view has not been opened in a browser. It has been tried in headless Edge (#459).
- `docs/SDK.md` and the rustdoc of `Scene3dPrimitive` say that 3D has run on software renderers only. It has been timed on an RTX 5060; #487 corrects the release notes, but not these two.
