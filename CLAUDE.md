# CLAUDE.md

Hướng dẫn cho người và công cụ làm việc trong repo `macon-engine`. Câu ngắn, lệnh y như CI (`.github/workflows/ci.yml`).

## 1. Bối cảnh

- Một workspace, một crate: `crates/macon-engine` (version `0.1.0-beta.1`, edition 2024, `MIT OR Apache-2.0`, `publish = false`).
- Engine là nền tảng runtime và đồ họa 2D dùng chung (wgpu, winit, cosmic-text). Không biết widget.
- Quan hệ một chiều: `macon-ui` phụ thuộc engine, không ngược lại.
- `docs/ARCHITECTURE.md` là tổng quan viết tay: các tầng, đường đi một khung, vòng đời tài nguyên, ranh giới, trạng thái tính năng.
- `docs/CODEMAP.md` là bản đồ module (tự sinh, kèm `docs/CODEMAP.json` máy đọc). Cách dùng engine: `docs/SDK.md`. Số đo và nghiên cứu: `docs/research/`.
- `docs/architecture/DEPENDENCY_RULES.md` và `docs/research/e6-spike.md` được mã và tài liệu tham chiếu nhưng KHÔNG có trong repo này. Đừng tìm hay tạo nội dung thay thế.

## 2. Lệnh

Job `check` (ubuntu, windows):

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo check --workspace --locked
cargo test --workspace --locked
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
```

Trên Windows, CI thay `cargo test --workspace` bằng phần không trùng job `gpu`: bỏ test lib và `GPU_TESTS`, giữ test tích hợp khác, ví dụ có test và doctest (danh sách lấy từ `cargo metadata`). Job `gpu` trên Windows chạy phần đó với `MACON_REQUIRE_GPU=1`; test lib chia ba phần theo `LIB_OFFSCREEN_1` trong `ci.yml`, module mới tự rơi vào phần còn lại.

Cùng job đó, cờ `tray` (icon khay, ADR 0024; tắt mặc định nên các lệnh trên không biên dịch nó):

```sh
cargo clippy --workspace --all-targets --locked --features macon-engine/tray -- -D warnings
cargo test -p macon-engine --locked --features tray --lib platform::tray
cargo test -p macon-engine --locked --features tray --test tray_dbus
```

`tray_dbus` chỉ chạy trên Linux, cần `dbus-run-session`; thiếu thì đỏ. Trên Linux `zbus` là dev-dependency của nó, nên được biên dịch cả khi tắt cờ.

Job `boundaries`:

```sh
python -m unittest discover -s tools -p "test_*.py"
python tools/check_boundaries.py
python tools/generate_codemap.py --check
```

Chạy một test GPU tích hợp (tên tệp trong `crates/macon-engine/tests/`, không có `.rs`):

```sh
MACON_REQUIRE_GPU=1 cargo test -p macon-engine --test <tên>
```

Kiểm biên dịch web như job `wasm` (cần `rustup target add wasm32-unknown-unknown`; chỉ biên dịch, chưa chạy trên trình duyệt):

```sh
RUSTFLAGS="-D warnings" cargo check -p macon-engine --target wasm32-unknown-unknown --locked
```

Kiểm biên dịch di động như job `mobile` (cần `rustup target add aarch64-linux-android aarch64-apple-ios`; chỉ `cargo check`, không link nên không cần NDK hay Xcode; chưa chạy trên thiết bị hay giả lập). CI chạy thêm cùng lệnh với `--tests`:

```sh
RUSTFLAGS="-D warnings" cargo check -p macon-engine --target aarch64-linux-android --locked
RUSTFLAGS="-D warnings" cargo check -p macon-engine --target aarch64-apple-ios --locked
```

Ví dụ headless như CI (adapter phần mềm, phải in `CHECK OK: 62 khung`):

```sh
cargo run -p macon-engine --locked --example runtime_headless -- --software --check --out target/runtime_headless
```

## 3. Quy ước

- `unsafe_code = "forbid"`.
- `missing_docs = "warn"` và clippy `-D warnings`: mục `pub` (kể cả module công khai) thiếu tài liệu là lỗi. `//!` đầu tệp là quy ước của repo, không bị lint ép (vd. `src/text/tests.rs` không có); tệp mới nên có.
- `tools/check_boundaries.py` giữ các ranh giới:
  - engine không phụ thuộc crate Macon nào;
  - API riêng của OS chỉ nằm trong module `platform`;
  - kiểu `wgpu`/`winit`/`glam`, và của các crate khay (`tray_icon`, `muda`, `winmsg_executor`, `ksni`), không lộ ở API công khai; ngoại lệ duy nhất là câu `pub use` `AndroidApp` ở `platform/android.rs` (`PUBLIC_REEXPORT_ALLOW`, vì vòng lặp sự kiện trên Android bắt buộc có nó);
  - `runtime/` không import `platform`, `headless`, `gpu` hay `offscreen`, và không dùng `winit`/`wgpu`;
  - `headless` được dùng `offscreen` (ngoại lệ có chủ đích, để dựng ảnh) nhưng không import trực tiếp `platform` hay `gpu`, và không dùng `winit`/`wgpu`;
  - không thêm vòng phụ thuộc giữa các module;
  - `std::time::Instant` chỉ nêu trong `src/time.rs` (seam thời gian, ADR 0018 QĐ-2); mã khác (trừ test) dùng `crate::time::Instant`.
- Sẵn sàng cho web (ADR 0018 mục 3): mã mới không thêm `Instant::now`, `SystemTime`, `std::thread`, `pollster`, `std::fs`, `std::env`, `std::process` ngoài mô-đun nền tảng/seam. Phụ thuộc chỉ native đặt dưới `cfg(not(target_arch = "wasm32"))`; riêng `arboard` chỉ dành cho desktop, đặt dưới `cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))`, và mã dùng nó (`platform/clipboard.rs`) theo đúng cổng đó. Điểm vào còn chặn luồng (vòng lặp cửa sổ, tạo GPU, headless thời gian thật) trả lỗi trên `wasm32` bằng `if cfg!(target_arch = "wasm32") { return Err(..) }` (`cfg!`, không `#[cfg]`, để phần sau vẫn biên dịch, không thành mã chết).
- `docs/CODEMAP.md` và `docs/CODEMAP.json` (bản máy đọc, schema mô tả ở đầu `CODEMAP.md`) do `tools/generate_codemap.py` sinh cùng lúc: KHÔNG sửa tay. Đổi module, mục `pub`, phương thức trong `impl`, `//!` hoặc test thì chạy `python tools/generate_codemap.py` rồi `python tools/generate_codemap.py --check`, và commit cả hai tệp. `--check` xác nhận nội dung trên đĩa; dùng checkout sạch khi cần xác nhận hai tệp trong commit. Chạy một lượt ghi tại một thời điểm: hai lượt đồng thời có thể để cặp lệch. Dòng mô tả crate là đoạn đầu của `//!` ở `lib.rs`. Bộ quét văn bản Rust dùng chung với `check_boundaries.py` nằm ở `tools/rust_scan.py`.
- Thêm test GPU tích hợp thì thêm đúng một dòng (tên tệp, không `.rs`) vào `GPU_TESTS` trong `ci.yml`.
- `PlatformEvent`, `Primitive`, `NamedKey`, `Key`, `PhysicalKey`, `CursorIcon`, `PinchPhase`, `TextureStatus`, `TextureFailure`, `Msaa` (và `Error`) là `#[non_exhaustive]`: bên ngoài crate `match` phải có nhánh `_`. Biến thể `PlatformEvent::Key`, `Pinch`, `FilesHovered` và `FilesDropped` cũng `#[non_exhaustive]`: dựng bằng `PlatformEvent::key(..)`/`key_with_physical(..)`, `pinch(..)`, `files_hovered(..)` và `files_dropped(..)`, pattern phải có `..`.
- `OffscreenConfig`, `HeadlessConfig`, `WindowConfig`, `ResourceBudget`, `ResourceStats`, `Diagnostics` là `#[non_exhaustive]`: ngoài crate dựng bằng `new`/`with_*`/`default()`, không dùng struct literal.
- `TrayConfig`, `TrayEvent` (cả từng biến thể) và `TrayError` (cờ `tray`) cũng `#[non_exhaustive]`: dựng cấu hình bằng `new`/`with_*`.
- `TextureInfo` là `#[non_exhaustive]` và chỉ để đọc (do `texture_info` trả về). `GlyphReport`, `TextStats` cũng vậy (do `TextSystem` trả về); cần dựng ngoài crate thì `default()` rồi gán trường.
- Ví dụ mở cửa sổ hoặc cần GPU trong rustdoc phải là ` ```no_run `; `cargo test --workspace` chạy doctest ở nơi không có GPU và không có màn hình.

## 4. Cảnh báo

- KHÔNG chạy nhiều tiến trình `cargo test` dùng GPU cùng lúc: khoá GPU chỉ có trong một tiến trình, nhiều tiến trình từng gây treo hoặc crash (xem `docs/research/gpu-concurrency.md`).
- Không chạy hai lệnh cargo trên cùng thư mục `target/` cùng lúc.
- Trên CI đặt `MACON_REQUIRE_GPU=1` để thiếu adapter là lỗi, không "xanh giả". Cục bộ thiếu adapter thì test in `SKIPPED`: đó không phải là qua.
- `MACON_UPDATE_GOLDEN` ghi đè ảnh golden. Chỉ dùng có chủ đích và phải xem lại ảnh trước khi commit.
- Ví dụ cửa sổ (`runtime_window`, `runtime_animation`) không chạy được trên CI, chỉ biên dịch.
- Không `cargo publish`, không bỏ `publish = false` (chưa kiểm tên crate và nhãn hiệu).

## 5. Ngôn ngữ

- Rustdoc (`//!`, `///`) của mục công khai viết tiếng Anh.
- Tài liệu khác, comment và rustdoc của mục không công khai viết tiếng Việt có dấu.
- Ngoại lệ: `README.md` viết tiếng Anh (bản nháp chờ chủ dự án duyệt).
- Code, identifier và thông báo commit theo lịch sử repo (tiếng Anh).
