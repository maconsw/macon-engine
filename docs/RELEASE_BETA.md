# Phát hành 0.1.0-beta.1 (kỹ thuật, chưa thực hiện)

Phạm vi đã chốt: tag `v0.1.0-beta.1` + GitHub pre-release, **chỉ mã nguồn**, **không** crates.io. Cắt sau E3.3 và E4.3/E4.4.
Tài liệu này là checklist và lệnh thủ công; chưa bump version, chưa tạo tag, chưa tạo release, không có workflow phát hành.
Số liệu bên dưới đo trên `main` = `ba245cf` (2026-12-10); chạy lại các lệnh trước khi cắt thật.

## 1. Gói `cargo package` (crate `macon-engine`)

Lệnh: `cargo package -p macon-engine --allow-dirty` (có bước Verify, không dùng `--no-verify`).

| Kiểm | Kết quả |
|---|---|
| Đóng gói | 39 tệp, 432 KiB (112,6 KiB nén); bước Verify biên dịch thành công |
| `tests/` | 0 tệp (`exclude = ["tests/"]`): không có `tests/fonts` (font Be Vietnam Pro, OFL) và không có `tests/golden` |
| Nội dung | `src/`, `examples/`, `Cargo.toml`, `Cargo.toml.orig`, `Cargo.lock`, `.cargo_vcs_info.json` |
| `LICENSE-MIT`, `LICENSE-APACHE` | **không có** trong gói (nằm ở gốc workspace, ngoài thư mục crate; cargo chỉ tự thêm `LICENSE*` trong thư mục crate) |
| README | **không có** (repo không có README; `Cargo.toml` không khai báo `readme`) |
| Metadata | cảnh báo `manifest has no documentation, homepage or repository` |
| Build từ `.crate` đã giải nén (không có `tests/`) | `cargo build --lib --examples` chạy được |
| `cargo test --lib` từ `.crate` đã giải nén | **không biên dịch được**: mã `#[cfg(test)]` trong `src/text.rs` và `src/text/caret.rs` dùng `include_bytes!("../tests/fonts/…")` |

Kết luận cho bản beta chỉ mã nguồn: **không cần sửa**, vì người dùng lấy mã từ git tag (có đủ `tests/`, `LICENSE-*`); `.crate` không được phát hành. Ghi rõ giới hạn trong ghi chú phát hành: "`cargo test` chạy từ cây git, không chạy từ `.crate`".

Nếu sau này phát hành lên crates.io (ngoài phạm vi beta), cần: (a) đặt bản sao `LICENSE-MIT` và `LICENSE-APACHE` vào `crates/macon-engine/` (và một test giữ chúng khớp bản ở gốc), (b) thêm README và `readme`, `repository`, `description` đầy đủ, (c) bỏ `publish = false` sau khi kiểm tên crate/nhãn hiệu, (d) quyết định giữa việc giữ font test ngoài gói (unit test không chạy từ `.crate`) hoặc đưa font vào gói (trái mục tiêu hiện tại là không đóng gói font).

## 2. Bump version (đề xuất, CHƯA làm)

Đã chạy thử rồi hoàn tác: đổi `version = "0.0.1"` thành `"0.1.0-beta.1"` ở `[workspace.package]` của `Cargo.toml` làm `Cargo.lock` đổi đúng một dòng (`macon-engine`), và `cargo check` / `cargo test --workspace --locked --no-run` biên dịch bình thường. Không có nơi nào khác trong repo ghi cứng `0.0.1`.

Khi PM báo cắt bản:
1. macon-engine: sửa `Cargo.toml` (version) + `Cargo.lock`; PR; CI đủ job; merge.
2. Tag `v0.1.0-beta.1` trên commit merge đó (mục 5).
3. macon-ui: sửa `Cargo.toml` (`[workspace.package] version` và `rev` của `macon-engine` thành commit đã tag) + `Cargo.lock`; chạy fmt, clippy, test, `tools/check_boundaries.py`, `cargo deny`, workflow `engine-compat`; PR; merge; tag macon-ui nếu cần.
`publish = false` giữ nguyên.

## 3. cargo-deny và hạn RUSTSEC-2026-0192

- `cargo deny --all-features check` (cục bộ 0.20.2) trên main: `advisories ok, bans ok, licenses ok, sources ok`; CI dùng 0.22.x và cùng kết quả nhờ `unmaintained = "all"` đặt rõ.
- Chỉ một advisory được bỏ qua: **RUSTSEC-2026-0192** (`ttf-parser` 0.25.1 không còn được bảo trì; chưa có CVE, không có bản vá). Đường duy nhất: `macon-engine` → `cosmic-text 0.19.0` → `fontdb 0.23.0` → `ttf-parser 0.25.1`. `cargo update --dry-run` không đưa ra bản `cosmic-text`/`fontdb` mới nào bỏ `ttf-parser`.
- **Hạn xem lại: trước 2027-03-10** (PM chốt). Việc cần làm khi tới hạn: kiểm `fontdb`/`cosmic-text` đã chuyển sang `skrifa` chưa; nếu rồi thì nâng và gỡ mục `ignore` ở **cả hai** repo (`macon-engine/deny.toml`, `macon-ui/deny.toml`); nếu chưa thì xem lại lý do và dời hạn bằng quyết định ghi lại.
- Trước khi cắt bản chạy lại `cargo deny --all-features check` ở cả hai repo.

## 4. Cổng trước khi cắt bản

- CI `main` của macon-engine và macon-ui xanh đủ job trên commit sẽ tag; gpu-linux không `SKIPPED`, không `HANG`, `binary n/n`.
- Lặp gpu-linux song song 20 lần trên commit sẽ tag (nhánh tạm, xoá sau khi chạy).
- Giới hạn đã biết ghi vào ghi chú phát hành: chưa kiểm cửa sổ thật (resize, sleep/resume, đổi GPU), IME/Telex thật, 60/120/144 Hz, Linux desktop, macOS; ví dụ cửa sổ chạy tay là BLOCKED; số đo hiệu năng là một máy, không phải tham chiếu; font test dưới SIL OFL 1.1 chỉ nằm trong `tests/`.

## 5. Lệnh thủ công (không có workflow phát hành)

Chạy bởi người có quyền, sau khi mục 2 và 4 xong. Mỗi lệnh ngoài phạm vi đọc đều cần xác nhận của người dùng.

```
git checkout main && git pull --ff-only
git tag -a v0.1.0-beta.1 -m "macon-engine 0.1.0-beta.1 (source only)"
git push origin v0.1.0-beta.1
gh release create v0.1.0-beta.1 --repo maconsw/macon-engine --prerelease \
  --title "0.1.0-beta.1" --notes-file RELEASE_NOTES.md
```

Không chạy `cargo publish`. Lặp lại cho macon-ui nếu có tag riêng. Mọi commit có `Signed-off-by`, không dòng AI trong commit/ghi chú.
