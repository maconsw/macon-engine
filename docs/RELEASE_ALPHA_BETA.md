# Phát hành: Developer Preview `0.1.0-alpha.1` và Desktop Beta `0.1.0-beta.1`

Chỉ tag + GitHub pre-release, mã nguồn, **không** crates.io. Tài liệu này chứa định nghĩa hai mốc, lệnh kỹ thuật và kết quả đo; chưa bump version, chưa tạo tag, chưa tạo release, không có workflow phát hành.
Số liệu đo trên `main` = `ba245cf` (2026-12-10); riêng mục 1 (số tệp/dung lượng gói) và kết quả `cargo deny` ở mục 3 đo lại trên `dd2c26a` (2026-12-11). Chạy lại trước khi cắt thật.

## 0. Hai mốc

| Mốc | Version | Ý nghĩa |
|---|---|---|
| **Developer Preview** | `0.1.0-alpha.1` | Bản xem trước cho lập trình viên: cắt sau E3.3 và E4.3/E4.4; giới hạn được ghi rõ trong ghi chú phát hành. Không phải bản đa dụng. |
| **Desktop Beta** | `0.1.0-beta.1` | Bản beta đa dụng cho desktop. **Không** cắt ngay sau E3.3 và E4.3/E4.4: cần đủ các điều kiện dưới đây. |

Điều kiện kỹ thuật của Desktop Beta (kiểm được):
- **E5 Graphics 2D**: clip (chữ nhật và bo góc; clip theo path không thuộc Beta), ảnh, path, gradient, MSAA hoàn tất; **Texture API công khai** (ADR 0013) hoàn tất.
- **Architecture Hardening** hoàn tất: A1 gỡ vòng `resource` <-> `render`; A2 tách `text.rs`; A3 tách runtime khỏi `platform.rs`; A4 tách GPU context khỏi `render.rs`. Cổng: toàn bộ test xanh và `tools/check_boundaries.py` không còn vòng phụ thuộc (mục miễn `CYCLE_ALLOW` đã gỡ).
- **README công khai** và tài liệu **SDK usage** có sẵn: quickstart (tạo `App`, `Context`, `DisplayList`, headless, các ví dụ `runtime_*`), rustdoc mức crate, `cargo doc` không cảnh báo.
- **Hardware Acceptance** (kiểm trên phần cứng thật): đã kiểm trên phần cứng hiện có (một máy NVIDIA + WARP/lavapipe); các mục "chưa kiểm tay" (DPI khác 100%, mất surface thật, minimize bằng tay) thì không coi là đạt (`docs/research/core-acceptance-status.md`). Giới hạn ghi ở `docs/research/stress-long-run.md` (đã merge qua #57); mốc alpha chấp nhận giới hạn này, beta thì không. **Ngoại lệ (chủ dự án, 2026-12-22):** Desktop Beta không đòi kiểm trên GPU AMD và Intel; ghi chú phát hành Beta phải nêu rõ engine chưa được kiểm trên hai hãng này. Các mục kiểm tay ở trên vẫn bắt buộc. **Mất surface thật (chủ dự án, 2026-12-22):** mục này đạt khi ứng dụng không sập và nhận được lỗi; engine tự phục hồi bề mặt (W-9, issue #220) để sau Beta. (Cập nhật: engine nay đã tạo lại bề mặt bị `Lost`, chưa kiểm trên cửa sổ thật; tiêu chí đạt ở trên không đổi.)

## 1. Gói `cargo package` (crate `macon-engine`)

Lệnh: `cargo package -p macon-engine --allow-dirty` (có bước Verify, không dùng `--no-verify`).

| Kiểm | Kết quả |
|---|---|
| Đóng gói | 76 tệp, 703,5 KiB (180,4 KiB nén) trên `dd2c26a` (trước đó 39 tệp, 432 KiB trên `ba245cf`: mã tăng); bước Verify biên dịch thành công |
| `tests/` | 0 tệp (`exclude = ["tests/"]`): không có `tests/fonts` (font Be Vietnam Pro, OFL) và không có `tests/golden` |
| Nội dung | `src/`, `examples/`, `Cargo.toml`, `Cargo.toml.orig`, `Cargo.lock`, `.cargo_vcs_info.json` |
| `LICENSE-MIT`, `LICENSE-APACHE` | **không có** trong gói (nằm ở gốc workspace, ngoài thư mục crate; cargo chỉ tự thêm `LICENSE*` trong thư mục crate) |
| README | **không có trong gói** (đo tại `ba245cf`, lúc repo chưa có README). Nay có `README.md` ở gốc repo, ngoài thư mục crate nên vẫn không vào gói; `Cargo.toml` không khai báo `readme` |
| Metadata | cảnh báo `manifest has no documentation, homepage or repository` |
| Build từ `.crate` đã giải nén (không có `tests/`) | `cargo build --lib --examples` chạy được |
| `cargo test --lib` từ `.crate` đã giải nén | **không biên dịch được**: mã `#[cfg(test)]` trong `src/text.rs` và `src/text/caret.rs` dùng `include_bytes!("../tests/fonts/…")` |

Kết luận cho bản chỉ mã nguồn: **không cần sửa**, vì người dùng lấy mã từ git tag (có đủ `tests/`, `LICENSE-*`); `.crate` không được phát hành. Ghi rõ giới hạn trong ghi chú phát hành: "`cargo test` chạy từ cây git, không chạy từ `.crate`".

Nếu sau này phát hành lên crates.io (ngoài phạm vi hai mốc này), cần: (a) đặt bản sao `LICENSE-MIT` và `LICENSE-APACHE` vào `crates/macon-engine/` (và một test giữ chúng khớp bản ở gốc), (b) thêm README và `readme`, `repository`, `description` đầy đủ, (c) bỏ `publish = false` sau khi kiểm tên crate/nhãn hiệu, (d) quyết định giữa việc giữ font test ngoài gói (unit test không chạy từ `.crate`) hoặc đưa font vào gói (trái mục tiêu hiện tại là không đóng gói font).

## 2. Bump version (chưa áp dụng)

Đã chạy thử rồi hoàn tác, cho cả `0.1.0-alpha.1` và `0.1.0-beta.1`: đổi `version = "0.0.1"` ở `[workspace.package]` của `Cargo.toml` làm `Cargo.lock` đổi đúng một dòng (`macon-engine`), và `cargo check` / `cargo test --workspace --locked --no-run` biên dịch bình thường. Không có nơi nào khác trong repo ghi cứng `0.0.1`. `publish = false` giữ nguyên.

Với macon-ui: `version` của workspace, `rev` của `macon-engine` (đổi sang commit đã tag) và `Cargo.lock`.

## 3. cargo-deny và hạn RUSTSEC-2026-0192

- `cargo deny --all-features check` (cục bộ 0.20.2) trên main: `advisories ok, bans ok, licenses ok, sources ok`; CI dùng 0.22.x và cùng kết quả nhờ `unmaintained = "all"` đặt rõ.
- Chỉ một advisory được bỏ qua: **RUSTSEC-2026-0192** (`ttf-parser` 0.25.1 không còn được bảo trì; chưa có CVE, không có bản vá). Đường duy nhất: `macon-engine` → `cosmic-text 0.19.0` → `fontdb 0.23.0` → `ttf-parser 0.25.1`. `cargo update --dry-run` không đưa ra bản `cosmic-text`/`fontdb` mới nào bỏ `ttf-parser`.
- **Hạn xem lại: trước 2027-03-10** (PM chốt). Việc cần làm khi tới hạn: kiểm `fontdb`/`cosmic-text` đã chuyển sang `skrifa` chưa; nếu rồi thì nâng và gỡ mục `ignore` ở **cả hai** repo (`macon-engine/deny.toml`, `macon-ui/deny.toml`); nếu chưa thì xem lại lý do và dời hạn bằng quyết định ghi lại.
- Chạy lại `cargo deny --all-features check` ở cả hai repo trước khi tag.

## 4. Lệnh thủ công (không có workflow phát hành)

Thay `<tag>` bằng `v0.1.0-alpha.1` hoặc `v0.1.0-beta.1`.

Trước khi tag, kiểm trên ĐÚNG commit sẽ tag:
- Cây làm việc sạch (`git status` không còn thay đổi).
- `version` trong `Cargo.toml` và `Cargo.lock` đồng nhất; chuỗi version cũ (`0.0.1`) không còn trong `README.md`, `docs/SDK.md`, `crates/macon-engine/src/lib.rs` (tìm bằng `git grep "0\.0\.1"`).
- CI xanh trên chính commit đó (không chỉ trên nhánh PR).
- `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` không cảnh báo.
- `cargo deny` đạt ở CẢ engine và macon-ui; hạn RUSTSEC-2026-0192 chưa quá.
- Đo lại số tệp/dung lượng gói trên commit phát hành thực tế và cập nhật mục 1.

```
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
MACON_REQUIRE_GPU=1 cargo test --workspace
cargo deny --all-features check
cargo package -p macon-engine --allow-dirty
git tag -a <tag> -m "macon-engine <tag> (source only)"
git push origin <tag>
gh release create <tag> --repo maconsw/macon-engine --prerelease --title "<tag>" --notes-file docs/RELEASE_NOTES.md
```

Trước khi chạy: gỡ biểu ngữ "BẢN NHÁP" và mục "Kiểm lại trước khi cắt" khỏi `docs/RELEASE_NOTES.md` (hoặc dùng bản sao đã chỉnh), vì tệp được dùng nguyên văn làm nội dung release.

Không chạy `cargo publish`.
