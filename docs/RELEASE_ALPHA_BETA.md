# Phát hành: Developer Preview `0.1.0-alpha.1` và Desktop Beta `0.1.0-beta.1`

Chỉ tag + GitHub pre-release, mã nguồn, **không** crates.io. Tài liệu này chứa định nghĩa hai mốc, lệnh kỹ thuật và kết quả đo. `v0.1.0-alpha.1` đã phát hành; với `0.1.0-beta.1` đã bump version, chưa tạo tag, chưa tạo release. Không có workflow phát hành.
Số liệu mục 1 và đường phụ thuộc ở mục 3 đo trên `main` = `fcda0a45` (2026-12-25). Chạy lại trên commit phát hành trước khi cắt thật.

## 0. Hai mốc

| Mốc | Version | Ý nghĩa |
|---|---|---|
| **Developer Preview** | `0.1.0-alpha.1` | Bản xem trước cho lập trình viên: cắt sau E3.3 và E4.3/E4.4; giới hạn được ghi rõ trong ghi chú phát hành. Không phải bản đa dụng. |
| **Desktop Beta** | `0.1.0-beta.1` | Bản beta đa dụng cho desktop. **Không** cắt ngay sau E3.3 và E4.3/E4.4: cần đủ các điều kiện dưới đây. |

Điều kiện kỹ thuật của Desktop Beta (kiểm được):
- **E5 Graphics 2D**: clip (chữ nhật và bo góc; clip theo path không thuộc Beta), ảnh, path, gradient, MSAA hoàn tất; **Texture API công khai** (ADR 0013) hoàn tất.
- **Architecture Hardening** hoàn tất: A1 gỡ vòng `resource` <-> `render`; A2 tách `text.rs`; A3 tách runtime khỏi `platform.rs`; A4 tách GPU context khỏi `render.rs`. Cổng: toàn bộ test xanh và `tools/check_boundaries.py` không còn vòng phụ thuộc (mục miễn `CYCLE_ALLOW` đã gỡ).
- **README công khai** và tài liệu **SDK usage** có sẵn: quickstart (tạo `App`, `Context`, `DisplayList`, headless, các ví dụ `runtime_*`), rustdoc mức crate, `cargo doc` không cảnh báo (CI kiểm ở job `check`, `RUSTDOCFLAGS="-D warnings"`; repo `macon-ui` cần bước riêng).
- **Hardware Acceptance** (kiểm trên phần cứng thật): đã kiểm trên phần cứng hiện có (một máy NVIDIA + WARP/lavapipe); các mục "chưa kiểm tay" (DPI khác 100%, mất surface thật, minimize bằng tay) thì không coi là đạt (`docs/research/core-acceptance-status.md`). Giới hạn ghi ở `docs/research/stress-long-run.md` (đã merge qua #57); mốc alpha chấp nhận giới hạn này, beta thì không. **Ngoại lệ (chủ dự án, 2026-12-22):** Desktop Beta không đòi kiểm trên GPU AMD và Intel; ghi chú phát hành Beta phải nêu rõ engine chưa được kiểm trên hai hãng này. Các mục kiểm tay ở trên vẫn bắt buộc. **Mất surface thật (chủ dự án, 2026-12-22):** mục này đạt khi ứng dụng không sập và nhận được lỗi; engine tự phục hồi bề mặt (W-9, issue #220) để sau Beta. (Cập nhật: engine nay đã tạo lại bề mặt bị `Lost`, chưa kiểm trên cửa sổ thật; tiêu chí đạt ở trên không đổi.) **MIỄN cho Beta 0.1.0-beta.1 (chủ dự án 2026-12-25):** bước kiểm tay mất surface thật ở quyết định 2026-12-22; issue #311 là giới hạn đã biết của Beta.

### 0.1 Đối chiếu điều kiện Beta (2026-12-25)

Mã: `main` = `fcda0a45`. Issue và PR đọc ngày 2026-12-25. Một mục chỉ ghi ĐẠT khi đủ "Done when" của issue theo dõi (mục không có issue: có bằng chứng trong mã hoặc CI); thiếu thì ghi CHƯA ĐẠT và nêu còn gì. Các lượt kiểm tay ngày 2026-12-23 (bản build từ `main`) và 2026-12-24 (engine `4d8ff350`, một phần trên `0ff74dc1`) đều chưa phải commit phát hành đóng băng.

| Điều kiện | Kết quả | Bằng chứng / còn thiếu |
|---|---|---|
| E5: clip chữ nhật và bo góc | MIỄN (P5) | Tính năng có: `ClipShape::Rect`, `ClipShape::RoundedRect` (#313); golden `cpu/clip_*` ở 4 tỉ lệ. P7 đạt (+3,62 %, ngưỡng +5 %; #347). P2 đạt (36 vòng, cận trên của khoảng tin cậy 95 %: +0,70 % ở cảnh lưới chữ, +0,32 % ở cảnh 400 hình, ngưỡng +2 %; `docs/research/beta-budgets.md` phần 5; #307). Còn: P5 (thời gian GPU, cần GPU thật) của `changes/WP-CLIP.md` mục 8 chưa đo (#290): MIỄN cho Beta 0.1.0-beta.1 (chủ dự án 2026-12-25); nên đo trên commit đóng băng khi có người ngồi máy RTX 5060. P4 (200 thẻ bo góc) đạt (+5,98 %, ngưỡng +10 %; `docs/research/clip-p4-p5.md`) Ngoài ngưỡng P4: `upload_ns` +80 % (khoảng 20 µs/khung), theo dõi ở #367, không chặn Beta. |
| E5: ảnh | ĐẠT (theo #286) | Vẽ được (#251), damage (#269), golden `image_*` ở 100/125/150/200 % (`tests/image.rs`). Khung không có ảnh trong ngân sách: p95 +1,3 % và +4,4 %, ngưỡng +5 % (#350, #318 đã đóng; `changes/WP-IMG.md` mục 13). `image_window` đã kiểm tay trên Windows (bình luận 2026-12-23 ở #286). Ngoài "Done when" (theo dõi ở #355): P1, P2 và I27 của `changes/WP-IMG.md` chưa làm |
| E5: path, gradient, MSAA | ĐẠT | `Primitive::Path`, `RectPrimitive::with_paint`, `PathPrimitive::with_paint`, `Msaa::{Off, X4, Auto}`; golden `cpu/path_*`, `cpu/gradient_*`. Phép đo trên GPU thật thuộc mốc Production (#290) |
| Texture API công khai (ADR 0013) | CHƯA ĐẠT | Đã có: API trên `Context` và `OffscreenRenderer`; ba trường `ResourceStats` của QĐ-11 (#343); P1, P2, P6 đạt trên bộ vẽ phần mềm (#347; hiệu P2 ra số âm, chưa rõ vì sao); `texture_window` đã kiểm tay các phím C, U, 3, D, X, B, K (2026-12-23) và L (2026-12-24: in `Ready`; log ghi một lần bấm L) (#288); `texture_window` in ba trường mới (log lượt DX12 ngày 2026-12-24, `0ff74dc1`, có đủ ba trường; #116). Test `texture_fields_settle_at_the_event_turn` (T63) đã có. `engine_contract` của macon-ui (bản `410129e`, ghim engine `fe26f9d`) đã có ba ca tối thiểu của `changes/WP-T4.md`: ứng dụng không vẽ chạy được không cần adapter, `match` `PlatformEvent` có nhánh `_`, `resource_stats` bằng `ResourceStats::default()` (chỉ đọc mã, không chạy lại). T61 đạt qua T60 và T63 (`changes/WP-T4.md` mục 3). `resource_stats_cost_timing` (T62) đã có; P8 chưa đo (cách kiểm ở `changes/WP-T4.md` mục 4): MIỄN cho Beta 0.1.0-beta.1 (chủ dự án 2026-12-25). t4b chuyển sang #174 (sau Beta), P8 sang #290. DX12 trên RTX 5060: `texture_window` kiểm tay đạt các phím C, U, 3, D, X, B, K, L (2026-12-24, `0ff74dc1`, #116). Còn: lệnh cửa sổ gửi từ lúc xử lý `TextureStatus` (#116) |
| Architecture Hardening | ĐẠT | `CYCLE_ALLOW = []`; CI đầy đủ xanh trên `fcda0a45`, gồm job `boundaries` |
| README và SDK usage | ĐẠT | `README.md` (Quick start), `docs/SDK.md`, rustdoc mức crate |
| `cargo doc` không cảnh báo, engine | ĐẠT | Bước trong job `check`, ubuntu và windows, `RUSTDOCFLAGS: -D warnings`. |
| `cargo doc` không cảnh báo, macon-ui | ĐẠT | Bước CI đã merge (macon-ui#102) |
| Kiểm tay trên Windows: DPI khác 100 %, thu nhỏ, mất surface thật, sleep, khung cửa sổ | CHƯA ĐẠT | Kiểm tay 2026-12-24 (`docs/research/core-acceptance-status.md`): khung tự vẽ, không chớp trắng lúc mở, từng mức 100/125/150/200 %, khoá máy, ngủ rồi thức (theo lời chủ dự án, không có log), rút màn hình phụ đạt; thu nhỏ và nhiều màn hình đạt ngày 2026-12-23 (#285). Còn: chạy lại, cùng soak 8 giờ, trên commit phát hành đóng băng (#116); bước kiểm tay mất surface thật: MIỄN cho Beta 0.1.0-beta.1 (chủ dự án 2026-12-25); chưa gây được (Win+Ctrl+Shift+B: ứng dụng vẫn vẽ nhưng không có `GpuRestored`), mất device thật cũng chưa thử; #311 (gồm nạp lại texture sau khi mất device thật) là giới hạn đã biết |
| Kiểm tay IME, clipboard, phím, tiêu đề, GPU thật | CHƯA ĐẠT | Kiểm tay 2026-12-24 (#116): Telex của Windows, copy/cắt/dán và dán từ Notepad, `set_title` tiếng Việt, bốn hình con trỏ, chữ có dấu chép sang Notepad và E-KEY-PHYS (Shift+1 nhả lệch thứ tự, log đủ sự kiện) đạt (phím, cuộn, Esc: theo lời người kiểm, log không có sự kiện, cần làm lại); bộ gõ kiểu Unikey đạt ngày 2026-12-23. R0-PROFILE (`frame_report -- window`, có che và thu nhỏ) đạt ngày 2026-12-24. Còn: tắt IME giữa lúc đang soạn (E-TXT5); khung gợi ý và `on_change` của U8b chưa ghi kết quả |
| Chạy cửa sổ dài giờ trên GPU thật | ĐẠT | Lượt `soak_window` 8 giờ xong ngày 2026-12-24 trên Windows 11, RTX 5060, Vulkan: mọi khung present, 243 `Resized`, không lỗi GPU, RSS +3 MiB (ngưỡng 32); `docs/research/stress-long-run.md` (#284). Mã `f6b504e1`, chưa phải commit phát hành đóng băng. Giới hạn: một máy; chương trình không phát hiện được cửa sổ bị che; thu nhỏ làm `FAIL` đã kiểm trên Windows bằng script (2026-12-24, Vulkan và DX12), Linux chưa |
| Bộ nhớ không tăng dần (soak 8 giờ, ngưỡng 32 MiB) | MIỄN | Tăng 86 MiB; nguồn ở phần Vulkan của NVIDIA, ngoài engine (#283). Chủ dự án chấp nhận là giới hạn đã biết của Desktop Beta (2026-12-23); issue vẫn mở. Không miễn lượt chạy cửa sổ dài giờ (#284) |
| GPU AMD và Intel | MIỄN | Ngoại lệ 2026-12-22; đã ghi ở `docs/RELEASE_NOTES.md` (#116) |
| Chuẩn bị phát hành: version, gói, `cargo deny`, ghi chú | CHƯA ĐẠT | Đã có: version đã bump, gói đo tại `fcda0a45` (mục 1), `cargo-deny` của CI đạt trên `fcda0a45`, mục giới hạn của Beta đã viết lại. Còn (#289): mục 0.2 |

Ngoài các điều kiện trên còn việc kiểm tay menu hệ thống Windows (#116). Ngày 2026-12-24, trên `0ff74dc1`, bước 1-4 của `docs/SDK.md` mục 9 đạt (`exit` khi menu mở, khi Alt+Space, khi đang kéo; `show_menu` khi đang Alt+Space). Bước 5-6 (`show_menu` khi đang kéo, và đối chứng) chưa kết luận: phím M không tới ứng dụng. Chưa thử từng mục của menu do ứng dụng mở.

### 0.2 Còn lại trước khi tag

| Việc | Ai làm |
|---|---|
| Không chặn tag (P5 và P8 đã MIỄN cho Beta 0.1.0-beta.1 (chủ dự án 2026-12-25)): nên đo P5 trên commit đóng băng (#290) | Người ngồi máy RTX 5060 |
| Chốt commit đóng băng; CI xanh trên đúng commit đó | PM |
| Trên commit đóng băng: chạy lại danh sách kiểm cửa sổ và soak 8 giờ; làm nốt menu bước 5-6 và từng mục menu, lệnh cửa sổ từ `TextureStatus`, tắt IME giữa lúc soạn, khung gợi ý và `on_change` của `form` (#116) | Người ngồi máy Windows |
| Trên commit đóng băng: chạy lại `cargo deny` và `cargo package`, cập nhật mục 1 | PM |
| macon-ui: bump version, ghim `rev` vào commit của tag, `cargo deny` | PM |
| Duyệt phần Platforms của `README.md` (viết lại 2026-12-25 theo bằng chứng kiểm tay) | Chủ dự án |
| `docs/RELEASE_NOTES.md`: đổi tiêu đề sang beta.1, gỡ chữ "bản nháp", bỏ phần của alpha.1 (mục 4) | PM |
| Duyệt tag và pre-release | Chủ dự án |

## 1. Gói `cargo package` (crate `macon-engine`)

Lệnh: `cargo package -p macon-engine --locked --allow-dirty` (có bước Verify, không dùng `--no-verify`); danh sách tệp bằng `--list`. Đo trên Linux, bản chép cây không có `.git`.

| Kiểm | Kết quả |
|---|---|
| Đóng gói | 281 tệp, 7,0 MiB (1,8 MiB nén); đóng gói từ cây git có thêm `.cargo_vcs_info.json` (282 tệp). Bước Verify biên dịch thành công |
| `tests/` | 0 tệp (`exclude = ["tests/"]`): không có `tests/fonts` (font Be Vietnam Pro, OFL) và không có `tests/golden` |
| Nội dung | `src/` (241 tệp, gồm cả module test), `examples/` (37 tệp), `Cargo.toml`, `Cargo.toml.orig`, `Cargo.lock`, và `.cargo_vcs_info.json` khi đóng gói từ cây git |
| `LICENSE-MIT`, `LICENSE-APACHE` | **không có** trong gói (nằm ở gốc workspace, ngoài thư mục crate; cargo chỉ tự thêm `LICENSE*` trong thư mục crate) |
| README | **không có trong gói**: `README.md` ở gốc repo, ngoài thư mục crate; `Cargo.toml` không khai báo `readme` |
| Metadata | cảnh báo `manifest has no documentation, homepage or repository` |
| Build từ `.crate` đã giải nén (không có `tests/`) | `cargo build --lib` chạy được; `cargo build --examples` **lỗi** ở đúng ba ví dụ `frame_report`, `term_grid_bench`, `text_bench` (`include_bytes!` font trong `tests/fonts/`) |
| `cargo test --lib` từ `.crate` đã giải nén | **không biên dịch được**: nhiều module `#[cfg(test)]` trong `src/` đọc tệp dưới `tests/` (font, mã dùng chung) |

Kết luận cho bản chỉ mã nguồn: **không cần sửa**, vì người dùng lấy mã từ git tag (có đủ `tests/`, `LICENSE-*`); `.crate` không được phát hành. Ghi rõ giới hạn trong ghi chú phát hành: "`cargo test` chạy từ cây git, không chạy từ `.crate`". Ba example đo hiệu năng cũng chỉ build được từ cây git.

Nếu sau này phát hành lên crates.io (ngoài phạm vi hai mốc này), cần: (a) đặt bản sao `LICENSE-MIT` và `LICENSE-APACHE` vào `crates/macon-engine/` (và một test giữ chúng khớp bản ở gốc), (b) thêm README và `readme`, `repository`, `description` đầy đủ, (c) bỏ `publish = false` sau khi kiểm tên crate/nhãn hiệu, (d) quyết định giữa việc giữ font test ngoài gói (unit test không chạy từ `.crate`) hoặc đưa font vào gói (trái mục tiêu hiện tại là không đóng gói font).

## 2. Bump version cho Beta (engine: đã áp dụng)

Phiên bản hiện tại: `0.1.0-beta.1`, ở `[workspace.package]` của `Cargo.toml` và trong `Cargo.lock`. Chuỗi phiên bản còn ghi cứng (đã đổi theo) ở `README.md`, `docs/SDK.md` (dòng mở đầu), `crates/macon-engine/src/lib.rs` (`//!`) và `CLAUDE.md`; chỗ nhắc tag `v0.1.0-alpha.1` trong hướng dẫn chuyển đổi thì giữ. `publish = false` giữ nguyên.

Với macon-ui (chưa làm): `version` của workspace, `rev` của `macon-engine` (đổi sang commit đã tag) và `Cargo.lock`.

## 3. cargo-deny và hạn RUSTSEC-2026-0192

- CI của `main` tại `fcda0a45` (2026-12-25, đã bump version): job `cargo-deny` đạt. CI dùng bản 0.22.x, `unmaintained = "all"` đặt rõ trong `deny.toml`.
- Chỉ một advisory được bỏ qua: **RUSTSEC-2026-0192** (`ttf-parser` 0.25.1 không còn được bảo trì; không có bản vá). Đường duy nhất trong `Cargo.lock`: `macon-engine` → `cosmic-text 0.19.0` → `fontdb 0.23.0` → `ttf-parser 0.25.1`.
- **Xem lại 2026-12-25: vẫn phải bỏ qua, nhưng lý do ghi trong `deny.toml` trước đó đã cũ.** Lý do đó là chờ `fontdb` chuyển sang `skrifa`. Thật ra `fontdb` 0.24.0 (2026-07-29) đã bỏ `ttf-parser`. Thứ đang chờ là `cosmic-text`: bản mới nhất trên crates.io (0.19.0) vẫn đòi `fontdb ^0.23`; nhánh `main` của nó đã dùng `fontdb` 0.24 nhưng chưa phát hành. Câu lý do và chú thích ở `deny.toml` đã sửa theo (hạn và phạm vi bỏ qua không đổi).
- **Hạn xem lại: trước 2027-03-10** (PM chốt). Việc cần làm khi tới hạn, hoặc sớm hơn nếu có bản mới: kiểm `cosmic-text` đã phát hành bản dùng `fontdb` 0.24 trở lên chưa; nếu rồi thì nâng và gỡ mục `ignore` ở **cả hai** repo (`macon-engine/deny.toml`, `macon-ui/deny.toml`); nếu chưa thì xem lại lý do và dời hạn bằng quyết định ghi lại.
- Chạy lại `cargo deny --all-features check` ở cả hai repo trước khi tag.

## 4. Lệnh thủ công (không có workflow phát hành)

Thay `<tag>` bằng `v0.1.0-beta.1`.

Trước khi tag, kiểm trên ĐÚNG commit sẽ tag:
- Cây làm việc sạch (`git status` không còn thay đổi).
- `version` trong `Cargo.toml` và `Cargo.lock` đồng nhất; chuỗi phiên bản cũ không còn ở các chỗ liệt kê tại mục 2 (tìm bằng `git grep "0\.1\.0-alpha\.1"`).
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

Trước khi chạy: gỡ chữ "bản nháp" ở mục giới hạn đã biết của Beta, rà lại mục đó theo issue còn mở, và gỡ mục "Kiểm lại trước khi cắt" khỏi `docs/RELEASE_NOTES.md` (hoặc dùng bản sao đã chỉnh), vì tệp được dùng nguyên văn làm nội dung release.

Không chạy `cargo publish`.
