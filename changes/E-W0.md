# E-W0: engine biên dịch sạch cho `wasm32-unknown-unknown`

ADR 0018 QĐ-2, mục 3, mục 4 hàng E-W0. Chủ dự án duyệt phụ thuộc `web-time` và một job CI kiểm biên dịch wasm
(2026-12-14, issue #115). Mục tiêu: chỉ BIÊN DỊCH sạch. Engine chưa chạy được trên trình duyệt (GPU bất đồng bộ là
E-W1). Hành vi native không đổi.

## 1. Thay đổi

### 1.1 Seam thời gian (QĐ-2)

- `macon_engine::time::Instant`: `pub use std::time::Instant` trên native, `pub use web_time::Instant` trên
  `wasm32`. `SystemClock::now`, `ManualClock`, `Clock` dùng kiểu này.
- **Lệch so với chữ của QĐ-2 ("dùng lại `runtime/time.rs`"):** tệp được CHUYỂN (`git mv`, không viết lại) thành
  module lá cấp cao `src/time.rs`. Vẫn chỉ có một module thời gian, và đường dẫn công khai `macon_engine::time`
  không đổi (trước là `pub use runtime::time`, nay là `pub mod time`). Lý do (đo): `profile.rs` cần kiểu seam
  (`FrameWork::presented_at`, `FrameProfiler::begin/finish`), mà `runtime` đã phụ thuộc `profile`. Thử
  `use crate::runtime::time::Instant` trong `profile.rs` thì `python tools/check_boundaries.py` báo:
  `vòng phụ thuộc giữa module profile, runtime: profile->runtime (profile.rs:18); runtime->profile
  (runtime/context.rs:12)`. `CYCLE_ALLOW` đang rỗng và không được nới. `time.rs` không import module nào của
  crate, nên module lá là đủ để phá vòng.
- Chỗ đổi `std::time::Instant` sang `crate::time::Instant` (mã không phải test):
  `gpu/context.rs`, `gpu/draw.rs`, `gpu/surface.rs`, `headless.rs`, `offscreen.rs`, `platform/mod.rs` (gồm
  `ControlFlow::WaitUntil` ở `control_flow`, lỗi E0631 của ADR mục 1.1), `profile.rs`, `runtime/context.rs`,
  `runtime/loop_state.rs`, `runtime/scheduler.rs`. Đường dẫn `crate::runtime::time::` (headless, platform, test
  của scheduler) thành `crate::time::`.
- Giữ `std::time::Instant` (chỉ test, chỉ chạy native): `damage/merge/tests.rs`, `gpu/damage_tests.rs`,
  watchdog `#[cfg(test)]` trong `gpu/lock.rs`, test trong `graphics/path.rs`, `graphics/shadow_ref/tests.rs`,
  `memory/tests.rs`, `runtime/clipboard.rs`, `text/bench_draw.rs`; `examples/` và `tests/` (chương trình native).
- API công khai có `Instant`: `Context::set_timer_at`, `Context::request_redraw_at`,
  `scheduler::Scheduler::{after, at, next_deadline, take_due}`, `time::Clock::now`. Tất cả
  nay là `macon_engine::time::Instant`, nên mọi host nhận cùng kiểu. Trên native đó là chính
  `std::time::Instant` (test `time::tests::native_seam_is_std_instant` gán và so `TypeId`), nên `macon-ui` không
  phải đổi. Bản `macon-ui` cục bộ (đọc mã, chưa biên dịch) chỉ nêu `std::time::Instant` ở
  `macon-ui/tests/engine_contract.rs:620,1079` (test native), không có trong `src/`.

### 1.2 Clipboard

- `arboard` chuyển sang `[target.'cfg(not(target_arch = "wasm32"))'.dependencies]`. `platform/clipboard.rs`: kiểu
  `SystemClipboard` là `ArboardBackend` trên native, stub `UnavailableClipboard` trên `wasm32` (đọc/ghi trả
  `ClipboardError::Unavailable`, không chặn, không panic). App chưa tới được stub: trên `wasm32` `platform::run` trả
  `Error::EventLoop` trước khi dựng backend; headless dùng `MemoryClipboard` trên mọi nền. Clipboard hệ thống trên
  web chưa được hỗ trợ; clipboard bất đồng bộ của trình duyệt là E-W2 (QĐ-10). Test `map_error` chỉ biên dịch ngoài
  `wasm32` (`cfg(all(test, not(target_arch = "wasm32")))`).

### 1.3 Điểm vào chặn luồng trên `wasm32`

Dùng `if cfg!(target_arch = "wasm32") { return Err(..) }` (`cfg!`, không phải `#[cfg]`): phần sau vẫn được biên
dịch trên wasm32 nên không có cảnh báo mã chết, và trên native điều kiện là hằng `false`. Chi tiết lỗi:
`error::WEB_UNSUPPORTED` = `"not supported on the web yet (ADR 0018, E-W1)"` (thông điệp lỗi của engine viết
tiếng Anh như các lỗi khác).

| Điểm vào | Lỗi trên `wasm32` | Vì sao chặn |
|---|---|---|
| `platform::run` | `Error::EventLoop` | vòng lặp `run_app`, tạo GPU bằng `pollster::block_on` |
| `gpu::Renderer::new` (nội bộ) | `Error::NoAdapter` | `pollster::block_on` xin adapter/device |
| `OffscreenRenderer::new` | `Error::NoAdapter` | `pollster::block_on`; `render` chờ error scope và đọc ảnh đồng bộ |
| `HeadlessRunner::run` với `TimeMode::Real` (và `headless::run` theo mặc định) | `Error::EventLoop` | `RealPacer` chờ bằng `Condvar::wait_timeout_while` (`headless.rs:205`) |

Các `block_on` còn lại (`gpu/scope.rs:22-23` mỗi khung, `offscreen.rs` error scope) chỉ chạy sau khi đã có GPU,
nên không tới được trên wasm32. Chúng giữ nguyên cho E-W1/E-W1b.

### 1.4 Phụ thuộc, CI, công cụ

- `web-time = "1.1"` chỉ cho `wasm32`. Nó đã có trong `Cargo.lock` (winit kéo trên web), nên `Cargo.lock` chỉ
  thêm `"web-time"` vào danh sách phụ thuộc của `macon-engine`; `--locked` qua trên home1. KHÔNG thêm
  `wasm-bindgen`/`web-sys`: E-W0 không cần.
- `deny.toml` không đổi. `[graph]` không giới hạn target, nên cargo-deny đã quét `web-time` (MIT OR Apache-2.0)
  qua winit từ trước.
- Job CI `wasm` (`ubuntu-latest`, `RUSTFLAGS=-D warnings`, `rustup target add wasm32-unknown-unknown`,
  `cargo check -p macon-engine --target wasm32-unknown-unknown --locked`, `timeout-minutes: 15`). Không có cache:
  không job nào khác của `ci.yml` dùng cache, nên "giống job khác" là không cache; thêm action cache (vd.
  `Swatinem/rust-cache`) là action bên thứ ba mới, cần duyệt riêng.
- `tools/check_boundaries.py` kiểm tra 6 (`check_std_instant`): `std::time::Instant` chỉ được nêu trong
  `src/time.rs`. So đường dẫn đầy đủ lấy từ bộ quét chung `tools/rust_scan.py` (parser `use` theo ngữ pháp: nhóm
  lồng, `self`, `::` đầu, `r#`; đường dẫn trong biểu thức/kiểu), không theo chữ: bí danh không tính (`Duration as
  Instant` không vi phạm, `Instant as I` vi phạm), glob `std::time::*` vi phạm, câu `use` parser không phân tích trọn
  mà có `Instant` thì báo (bảo thủ). Bỏ comment, chuỗi, phạm vi `cfg(test)` và tệp chỉ nạp trong test. Giới hạn:
  không phân giải bí danh của module (`use std::time as t`), macro, và chỉ quét `src/`. Test trong
  `tools/test_check_boundaries.py` (`StdInstant`, `StdInstantEndToEnd`).
- Tài liệu: `CLAUDE.md` (lệnh wasm, quy tắc seam và "sẵn sàng cho web"), `docs/SDK.md` (kiểu thời điểm, giới hạn
  web, clipboard web), `docs/RELEASE_NOTES.md` (Chưa phát hành), `docs/CODEMAP.*` sinh lại.

## 2. Biên dịch `wasm32` thật (home1, rustc 1.100.1, target đã cài sẵn)

`cargo check -p macon-engine --target wasm32-unknown-unknown --locked`:

| Lần | Trạng thái mã | Kết quả |
|---|---|---|
| 1 | `ee325be` (origin/main), chưa sửa | **8 lỗi**, tất cả trong `arboard` 3.7.0 (E0433, E0425: `platform::{Get, Set, Clear, Clipboard}` không có nền wasm). Như ADR mục 1.1 lần 1 |
| 2 | đủ thay đổi mã (seam + arboard theo cfg + điểm vào), `RUSTFLAGS=-D warnings` | **0 lỗi, 0 cảnh báo**, 36,4 s từ đầu (home1, `-j 8`, không cache) |

Lỗi E0631 (`ControlFlow::WaitUntil`) của ADR lần 2 không hiện ra vì seam đã có trước lần 2 của WP này.
Gate đầy đủ trên home1 (lượt `ew0-gate-1`, rev `94fa542` cộng tài liệu chưa commit, 331 s, `REMOTE_EXIT=0`):
`cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings && RUSTDOCFLAGS="-D warnings"
cargo doc --workspace --no-deps --locked && MACON_REQUIRE_GPU=1 cargo test --workspace --locked && python3
tools/check_boundaries.py && python3 -m unittest discover -s tools -p test_*.py && python3 tools/generate_codemap.py
--check && python3 tools/check_user_docs.py && RUSTFLAGS="-D warnings" cargo check -p macon-engine --target
wasm32-unknown-unknown --locked`. Kết quả: 37 binary test `ok`, 1006 test qua, 0 `FAILED`, 0 `panicked`, 0
`SKIPPED` (đọc từ log đầy đủ sau lượt chạy, không lọc trên home1); công cụ: `Ran 273 tests ... OK`; wasm32 lần 3:
0 lỗi, 0 cảnh báo (37,5 s). Cảnh báo duy nhất trong log là `unused workspace dependency macon-engine` của
`Cargo.toml` gốc, có từ trước (tệp đó không đổi).

## 3. Điều bác bỏ hoặc chỉnh so với ADR 0018 mục 1.2 (đọc mã)

- `std::thread::spawn` ở `gpu/lock.rs` và `std::process::abort` ở `gpu/lock.rs` đều nằm trong mã `#[cfg(test)]`
  (watchdog test: `spawn_watch`, `test_gpu`, `test_watchdog`), không phải điểm chặn của sản phẩm.
- `std::thread::scope` ở `runtime/scheduler.rs:534` nằm trong `mod tests` (`#[cfg(test)]` dòng 299).
- `MACON_REQUIRE_GPU` ở `gpu/context.rs` nằm trong test (`window_gpu_has_no_blocking_timer`); mã sản phẩm không
  đọc `std::env`.
- Bảng 1.2 THIẾU: headless chờ bằng `Condvar` (`RealPacer::wait`, và `VirtualPacer::wait` khi không còn hẹn nào,
  `headless.rs:243`). Bản thời gian thật được chặn ở `HeadlessRunner::run` (mục 1.3). Bản thời gian ảo chỉ chờ khi
  app không có hẹn, không có `duration` và chưa `exit`: trên native nó chờ `wake` từ luồng khác, trên web sẽ
  panic ở `Condvar::wait`. KHÔNG chặn ở E-W0 (scheduler hợp tác là E-W2, QĐ-4). Điều kiện này ghi trong
  `docs/SDK.md` (giới hạn web) và rustdoc của `HeadlessRunner::run`.

## 4. Native không đổi

- Trên native seam là chính `std::time::Instant` (re-export, không bọc), nên `Instant::now()` qua seam không
  chậm hơn std: **không đổi do cùng kiểu** (không bench; test `native_seam_is_std_instant` là bằng chứng lúc biên
  dịch). Các nhánh `cfg!(target_arch = "wasm32")` là hằng `false` trên native.
- Không đổi đường vẽ, shader hay golden; ngân sách hiệu năng hiện có không đổi do không đổi mã chạy trên native.

## 5. Chưa kiểm

- Giai đoạn sau `cargo check`: sinh mã và liên kết (`cargo build --target wasm32-unknown-unknown`),
  `wasm-bindgen`, kích thước gói.
- Chạy thật trên trình duyệt (E-W1), và mọi `block_on`/`Condvar` còn lại (mục 1.3, 3).
- `cargo clippy` và test cho target wasm32 (test chỉ chạy native). Lượt tham khảo `ew0-r1-wasm-tests-1` (home1,
  `cargo check -p macon-engine --target wasm32-unknown-unknown --locked --lib --tests`, không phải gate):
  `REMOTE_EXIT=101`. Lỗi đều ở mã test có từ trước: E0277 (kiểu `wgpu` nền web không `Send` qua `std::thread`) ở
  `gpu/context.rs`, `gpu/text_render.rs`, `gpu/timer.rs`, `offscreen.rs`, `tests/hardening_repro.rs`,
  `tests/hardening_repro2.rs`; E0308 (`std::time::Instant` truyền vào API seam) ở test của `runtime/clipboard.rs`.
  `platform/clipboard.rs` không còn trong danh sách. Biên dịch test cho wasm32 ngoài phạm vi E-W0.
- `cargo deny check` trên home1: `cargo-deny` chưa cài ở đó (`error: no such command: deny`); chỉ job `deny` của CI
  kiểm.
- Thời gian job CI `wasm` lần đầu (ngân sách <= 8 phút): chưa có lần chạy CI (chưa push). Trên home1 phần
  `cargo check` mất 36,4 s; CI còn tải crate và cài target.
- `macon-ui` chưa biên dịch wasm32 (U-W1).

## 6. Sửa theo Codex ew0-r1

| Phát hiện | Sửa | Commit |
|---|---|---|
| Bộ kiểm seam: lọt `std::time::r#Instant`, bắt nhầm `{Duration as Instant}` | So đường dẫn đầy đủ qua parser `use` của `rust_scan` (mục 1.4); 20 ca mới: 14 cách viết vi phạm, 5 cách không vi phạm, 1 ca hai câu (gồm hai ca hồi quy), 5 mutation đều bị test bắt; bản regex cũ trượt 8 ca mới | `40e3ad0` |
| Test `map_error` không biên dịch trên wasm32 | `#[cfg(all(test, not(target_arch = "wasm32")))]`; job CI giữ `cargo check` | `e71191c` |
| SDK: clipboard web "mọi lệnh ra `Err(Unavailable)`" | SDK và doc module: clipboard hệ thống chưa hỗ trợ trên web, `Unavailable` chỉ của stub, `platform::run` trả `Error::EventLoop`, headless dùng bộ nhớ | `3137292` |
| SDK: headless ảo "không bị chặn" | Ghi điều kiện chờ `Condvar` trong SDK và rustdoc `HeadlessRunner::run`; xử lý vẫn ở E-W2 | `7bcf0c9` |
| Đường dẫn máy cục bộ trong báo cáo | `macon-ui/tests/engine_contract.rs`; quét tệp đổi và thông điệp commit: không còn `D:\`/`C:\Users` | (commit này) |

Gate trên home1 (lượt `ew0-r1-gate-1`, rev `7bcf0c9`, `REMOTE_EXIT=0`): cùng chuỗi lệnh như mục 2. Kết quả (đọc log
đầy đủ): 37 binary test `ok`, 1006 test qua, 0 `FAILED`/`panicked`/`SKIPPED`; công cụ `Ran 275 tests ... OK`;
ranh giới, CODEMAP, `check_user_docs` OK; wasm32 0 lỗi, 0 cảnh báo (30,8 s).
