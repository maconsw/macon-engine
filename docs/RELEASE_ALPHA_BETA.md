# Phát hành: Developer Preview `0.1.0-alpha.1`, Desktop Beta `0.1.0-beta.1` và `0.1.0-beta.2`

Chỉ tag + GitHub pre-release, mã nguồn, **không** crates.io. Tài liệu này chứa định nghĩa các mốc, lệnh kỹ thuật và kết quả đo. `v0.1.0-alpha.1` đã phát hành; `v0.1.0-beta.1` đã gắn tag tại `e64c296a` ngày 2026-12-25 (pre-release); kiểm tay và lượt chạy 8 giờ trên đúng commit này chưa làm. `0.1.0-beta.2` đang chuẩn bị (2026-12-27): đã đổi phiên bản, chưa gắn tag; kiểm tay (#116) và lượt chạy 8 giờ cũng chưa làm. Không có workflow phát hành.
Gói (mục 1) và đường phụ thuộc (mục 3) đo ngày 2026-12-27. Chạy lại trên commit phát hành. Việc còn lại theo thứ tự: mục 4.

## 0. Các mốc

| Mốc | Version | Ý nghĩa |
|---|---|---|
| **Developer Preview** | `0.1.0-alpha.1` | Bản xem trước cho lập trình viên: cắt sau E3.3 và E4.3/E4.4; giới hạn được ghi rõ trong ghi chú phát hành. Không phải bản đa dụng. |
| **Desktop Beta** | `0.1.0-beta.1` | Bản beta đa dụng cho desktop. **Không** cắt ngay sau E3.3 và E4.3/E4.4: cần đủ các điều kiện dưới đây. |
| **Desktop Beta, bản thứ hai** | `0.1.0-beta.2` | Bản beta sau `0.1.0-beta.1`, thêm các API thử nghiệm (nhóm tứ giác, 3D, chụm hai ngón, kéo thả tệp, gỡ khỏi trang web) và sửa lỗi. Không phá vỡ API của beta.1. |

Điều kiện kỹ thuật của Desktop Beta (kiểm được):
- **E5 Graphics 2D**: clip (chữ nhật và bo góc; clip theo path không thuộc Beta), ảnh, path, gradient, MSAA hoàn tất; **Texture API công khai** (ADR 0013) hoàn tất.
- **Architecture Hardening** hoàn tất: A1 gỡ vòng `resource` <-> `render`; A2 tách `text.rs`; A3 tách runtime khỏi `platform.rs`; A4 tách GPU context khỏi `render.rs`. Cổng: toàn bộ test xanh và `tools/check_boundaries.py` không còn vòng phụ thuộc (mục miễn `CYCLE_ALLOW` đã gỡ).
- **README công khai** và tài liệu **SDK usage** có sẵn: quickstart (tạo `App`, `Context`, `DisplayList`, headless, các ví dụ `runtime_*`), rustdoc mức crate, `cargo doc` không cảnh báo (CI kiểm ở job `check`, `RUSTDOCFLAGS="-D warnings"`; repo `macon-ui` cần bước riêng).
- **Hardware Acceptance** (kiểm trên phần cứng thật): đã kiểm trên phần cứng hiện có (một máy NVIDIA + WARP/lavapipe); các mục "chưa kiểm tay" (DPI khác 100%, mất surface thật, minimize bằng tay) thì không coi là đạt (`docs/research/core-acceptance-status.md`). Giới hạn ghi ở `docs/research/stress-long-run.md` (đã merge qua #57); mốc alpha chấp nhận giới hạn này, beta thì không. **Ngoại lệ (chủ dự án, 2026-12-22):** Desktop Beta không đòi kiểm trên GPU AMD và Intel; ghi chú phát hành Beta phải nêu rõ engine chưa được kiểm trên hai hãng này. Các mục kiểm tay ở trên vẫn bắt buộc. **Mất surface thật (chủ dự án, 2026-12-22):** mục này đạt khi ứng dụng không sập và nhận được lỗi; engine tự phục hồi bề mặt (W-9, issue #220) để sau Beta. (Cập nhật: engine nay đã tạo lại bề mặt bị `Lost`, chưa kiểm trên cửa sổ thật; tiêu chí đạt ở trên không đổi.) **MIỄN cho Beta 0.1.0-beta.1 (chủ dự án 2026-12-25):** bước kiểm tay mất surface thật ở quyết định 2026-12-22; issue #311 là giới hạn đã biết của Beta.

### 0.1 Đối chiếu điều kiện Beta (2026-12-25)

Bảng này là của `0.1.0-beta.1`; chưa đối chiếu lại cho `0.1.0-beta.2`. Các dòng CHƯA ĐẠT về kiểm tay vẫn chưa làm.

Mã: `main` = `fe7ee82e`. Sau đó `main` thêm #449, #453 đến #457, #461 và #463 (tới `1efae06b`), không đổi kết luận nào trong bảng; phần người dùng thấy đã có trong ghi chú phát hành. CI của commit đóng băng xem ở bước 5, mục 4. Issue, PR và CI đọc ngày 2026-12-25. ĐẠT là đủ "Done when" của issue theo dõi, hoặc có bằng chứng trong mã hay CI. Kiểm tay ngày 2026-12-23 (bản build từ `main`) và 2026-12-24 (`4d8ff350`, một phần `0ff74dc1`) không phải trên commit phát hành. Từ `0ff74dc1` tới `1efae06b`, `src/platform` và `src/gpu` đổi 104 tệp (tính cả test), nên phải kiểm lại thật.

| Điều kiện | Kết quả | Bằng chứng |
|---|---|---|
| E5: clip chữ nhật và bo góc | ĐẠT, trừ P5 | #313; golden `cpu/clip_*` ở 4 tỷ lệ; P2, P4, P7 trong ngưỡng (`docs/research/beta-budgets.md`, `docs/research/clip-p4-p5.md`, #347) |
| E5: ảnh | ĐẠT | #251, #269; golden `image_*` ở 4 tỷ lệ; `image_window` kiểm tay 2026-12-23 (#286) |
| E5: path, gradient, MSAA | ĐẠT | `Primitive::Path`, `with_paint`, `Msaa::{Off, X4, Auto}`; golden `cpu/path_*`, `cpu/gradient_*` |
| Texture API công khai (ADR 0013) | CHƯA ĐẠT | API, ba trường `ResourceStats` (#343) và test có trên `main`; `texture_window` kiểm tay đạt trên Vulkan (2026-12-23, 2026-12-24) và DX12 (2026-12-24). Còn một việc: lệnh cửa sổ gửi từ lúc xử lý `TextureStatus` (#116) |
| Architecture Hardening | ĐẠT | `CYCLE_ALLOW = []`; job `boundaries` xanh trên `fe7ee82e` |
| README và SDK usage | ĐẠT | Làm lại như người mới trên cây `fe7ee82e` (máy build Linux): 18 khối mã độc lập của `README.md` và `docs/SDK.md` biên dịch được trong một dự án mới (dependency kiểu `path`, chưa thử kiểu `git`); ví dụ headless của README chạy được; bốn ví dụ không cửa sổ của `docs/SDK.md` mục 10 chạy được |
| `cargo doc` không cảnh báo, engine | ĐẠT | Job `check`, ubuntu và windows, xanh trên `fe7ee82e` |
| `cargo doc` không cảnh báo, macon-ui | ĐẠT | Bước CI đã merge (macon-ui#102); CI của macon-ui xanh trên `e18df763` |
| Cửa sổ thật trên Windows: tỷ lệ khác 100 %, thu nhỏ, ngủ rồi thức, khung cửa sổ | CHƯA ĐẠT | Mọi mục đạt trên bản phát triển (`docs/research/core-acceptance-status.md`, #285). Còn: chạy lại trên commit đóng băng (#116) |
| IME, clipboard, phím, tiêu đề, GPU thật | CHƯA ĐẠT | Phần lớn đạt ngày 2026-12-24 (#116). Còn: tắt IME giữa lúc soạn; khung gợi ý và `on_change` của `form`; phím, cuộn, Esc làm lại vì log không có sự kiện |
| Menu hệ thống Windows | CHƯA ĐẠT | Bước 1-4 của `docs/SDK.md` mục 9 đạt ngày 2026-12-24 (`0ff74dc1`). Còn: bước 5-6 và từng mục của menu (#116) |
| Cửa sổ chạy 8 giờ trên GPU thật | ĐẠT trên `f6b504e1` | 2026-12-24, RTX 5060, Vulkan: bộ nhớ +3 MiB (ngưỡng 32), không lỗi GPU (`docs/research/stress-long-run.md`). Phải chạy lại trên commit đóng băng (#116) |
| Version, gói, `cargo deny`, ghi chú | ĐẠT trên `fe7ee82e` | Version `0.1.0-beta.1`; gói ở mục 1; job `cargo-deny` xanh; `docs/RELEASE_NOTES.md` đã viết cho Beta. Đo lại trên commit đóng băng |

**Được miễn** (người miễn: chủ dự án)

| Mục | Ngày | Ghi chú |
|---|---|---|
| Kiểm trên GPU AMD và Intel | 2026-12-22 | Ghi chú phát hành đã nêu |
| Bộ nhớ tăng quá 32 MiB trong soak offscreen 8 giờ | 2026-12-23 | Khoảng 4 MiB mỗi giờ, Vulkan của NVIDIA; #283 vẫn mở |
| Clip P5 (thời gian GPU) | 2026-12-25 | Theo dõi ở #290 |
| Texture P8 (thời gian `resource_stats`) | 2026-12-25 | Theo dõi ở #290 |
| Kiểm tay mất surface thật | 2026-12-25 | #311 là giới hạn đã biết |

**Issue còn mở gắn với Desktop Beta.** Không issue nào có nhãn hay milestone cho Beta. Theo nội dung: #283 (đã miễn), #289 (việc này), #116 (phần "Chặn Desktop Beta"). #452 (bộ nhớ lúc rảnh) không chặn Beta (PM chốt 2026-12-25); ghi chú phát hành đã nêu kèm số đo.

### 0.2 Rủi ro với CI của commit đóng băng

Bước "Test đơn vị cần font" của job GPU trên Windows (WARP) từng có hạn 20 phút và đã sát hạn. Lượt của `69217612` đỏ chỉ vì hết giờ ở bước này.

| Commit | Thời gian bước | Kết quả |
|---|---|---|
| `6a991184` | 15 phút 25 giây | xanh |
| `42c5399c` | 14 phút 0 giây | xanh |
| `41bf1855` | 10 phút 47 giây | xanh |
| `53c3fd77` | 19 phút 26 giây | xanh |
| `69217612` | hết 20 phút | đỏ |
| `fe7ee82e` | 19 phút 23 giây | xanh |

Bảng trên là trước beta.1. Từ #524 (2026-12-27), test đơn vị trên Windows chia làm ba job chạy song song, mỗi job hạn 35 phút; ở lượt CI của #525, ba job mất 9 phút 18 giây, 10 phút 44 giây và 16 phút 25 giây, đều xanh. Vì sao bước chậm dần thì chưa tìm.

## 1. Gói `cargo package` (crate `macon-engine`)

Lệnh: `cargo package -p macon-engine --locked --allow-dirty` (có bước Verify, không dùng `--no-verify`); danh sách tệp bằng `--list`. Đo trên Linux ngày 2026-12-27, mã của `main` = `ecc8ebff` cộng phần đổi phiên bản `0.1.0-beta.2`, bản chép cây không có `.git`.

| Kiểm | Kết quả |
|---|---|
| Đóng gói | 370 tệp, 2,3 MiB nén (2.374.387 byte); 8,7 MiB khi giải nén. Đóng gói từ cây git có thêm `.cargo_vcs_info.json` (371 tệp). Bước Verify biên dịch thành công |
| `tests/` | 0 tệp (`exclude = ["tests/"]`, loại cả 5 tệp trong các thư mục `src/**/tests/`): không có `tests/fonts` (font Be Vietnam Pro, OFL) và không có `tests/golden` |
| Nội dung | `src/` (318 tệp, gồm cả module test), `examples/` (49 tệp), `Cargo.toml`, `Cargo.toml.orig`, `Cargo.lock`, và `.cargo_vcs_info.json` khi đóng gói từ cây git |
| `LICENSE-MIT`, `LICENSE-APACHE` | **không có** trong gói (nằm ở gốc workspace, ngoài thư mục crate; cargo chỉ tự thêm `LICENSE*` trong thư mục crate) |
| README | **không có trong gói**: `README.md` ở gốc repo, ngoài thư mục crate; `Cargo.toml` không khai báo `readme` |
| Metadata | cảnh báo `manifest has no documentation, homepage or repository` |
| Build từ `.crate` đã giải nén (không có `tests/`) | `cargo build --lib` chạy được; `cargo build --examples` **lỗi** ở các ví dụ `include_bytes!` font trong `tests/fonts/`. Đo tại `fcda0a45`: ba ví dụ `frame_report`, `term_grid_bench`, `text_bench`. Tại `0.1.0-beta.2` mới đọc mã: thêm `web_map`, thành bốn |
| `cargo test --lib` từ `.crate` đã giải nén | **không biên dịch được**: nhiều module `#[cfg(test)]` trong `src/` đọc tệp dưới `tests/` (font, mã dùng chung) |

Kết luận cho bản chỉ mã nguồn: **không cần sửa**, vì người dùng lấy mã từ git tag (có đủ `tests/`, `LICENSE-*`); `.crate` không được phát hành. Ghi rõ giới hạn trong ghi chú phát hành: "`cargo test` chạy từ cây git, không chạy từ `.crate`". Ba example đo hiệu năng và `web_map` cũng chỉ build được từ cây git.

Nếu sau này phát hành lên crates.io (ngoài phạm vi các mốc này), cần: (a) đặt bản sao `LICENSE-MIT` và `LICENSE-APACHE` vào `crates/macon-engine/` (và một test giữ chúng khớp bản ở gốc), (b) thêm README và `readme`, `repository`, `description` đầy đủ, (c) bỏ `publish = false` sau khi kiểm tên crate/nhãn hiệu, (d) quyết định giữa việc giữ font test ngoài gói (unit test không chạy từ `.crate`) hoặc đưa font vào gói (trái mục tiêu hiện tại là không đóng gói font).

## 2. Bump version cho Beta (engine: đã áp dụng)

Phiên bản hiện tại: `0.1.0-beta.2`, ở `[workspace.package]` của `Cargo.toml` và trong `Cargo.lock`. Chuỗi phiên bản còn ghi cứng (đã đổi theo) ở `README.md`, `docs/SDK.md` (dòng mở đầu), `crates/macon-engine/src/lib.rs` (`//!`) và `CLAUDE.md`; chỗ nhắc tag `v0.1.0-alpha.1` và `v0.1.0-beta.1` trong hướng dẫn chuyển đổi thì giữ. `publish = false` giữ nguyên.

Với macon-ui (chưa làm): `version` của workspace, `rev` của `macon-engine` (đổi sang commit đã tag) và `Cargo.lock`.

## 3. cargo-deny và hạn RUSTSEC-2026-0192

- CI của PR #525 (2026-12-27): job `cargo-deny` đạt. Commit đổi phiên bản: xem job này ở CI của PR #526. Máy build Linux không có `cargo-deny`, nên bằng chứng là job này. CI dùng bản 0.22.x, `unmaintained = "all"` đặt rõ trong `deny.toml`.
- Chỉ một advisory được bỏ qua: **RUSTSEC-2026-0192** (`ttf-parser` 0.25.1 không còn được bảo trì; không có bản vá). Đường duy nhất trong `Cargo.lock`: `macon-engine` → `cosmic-text 0.19.0` → `fontdb 0.23.0` → `ttf-parser 0.25.1`; `cargo tree -i ttf-parser --target all` xác nhận trên `fe7ee82e`.
- **Xem lại 2026-12-25: vẫn phải bỏ qua, nhưng lý do ghi trong `deny.toml` trước đó đã cũ.** Lý do đó là chờ `fontdb` chuyển sang `skrifa`. Thật ra `fontdb` 0.24.0 (2026-07-29) đã bỏ `ttf-parser`. Thứ đang chờ là `cosmic-text`: bản mới nhất trên crates.io (0.19.0) vẫn đòi `fontdb ^0.23`; nhánh `main` của nó đã dùng `fontdb` 0.24 nhưng chưa phát hành. Câu lý do và chú thích ở `deny.toml` đã sửa theo (hạn và phạm vi bỏ qua không đổi).
- **Hạn xem lại: trước 2027-03-10** (PM chốt). Việc cần làm khi tới hạn, hoặc sớm hơn nếu có bản mới: kiểm `cosmic-text` đã phát hành bản dùng `fontdb` 0.24 trở lên chưa; nếu rồi thì nâng và gỡ mục `ignore` ở **cả hai** repo (`macon-engine/deny.toml`, `macon-ui/deny.toml`); nếu chưa thì xem lại lý do và dời hạn bằng quyết định ghi lại.
- Trước khi tag: job `cargo-deny` phải xanh ở cả hai repo.

## 4. Các bước ngày phát hành

Làm đúng thứ tự. Không có workflow phát hành; không chạy `cargo publish`. Lệnh viết cho Git Bash, chạy ở gốc repo.

Nội dung của commit được tag không cần sửa vào phút chót: `README.md`, `docs/SDK.md` và `docs/RELEASE_NOTES.md` đã viết để đúng cả trước lẫn sau khi tag: mức kiểm trong đó ghi theo mốc 2026-12-27 và trỏ tới #116. Kết quả kiểm trên commit đóng băng ghi vào #116 và #289, KHÔNG commit, để commit được kiểm và commit được tag là một.

### Trước khi đóng băng

| # | Việc | Ai làm |
|---|---|---|
| 1 | Xem thời gian ba job test đơn vị trên WARP ở lượt CI gần nhất, hạn 35 phút (mục 0.2) | PM |
| 2 | Chốt PR nào vào Beta, rồi ngừng merge vào `main`; hoặc, khi chủ dự án cho, cắt nhánh `release/0.1.0-beta.2` để `main` merge tiếp. Xem danh sách đang mở: `gh pr list --repo maconsw/macon-engine --state open` | PM |
| 3 | Có gì merge sau `ecc8ebff` thì rà lại "Giới hạn đã biết" trong `docs/RELEASE_NOTES.md` | PM |
| 4 | Duyệt `README.md` (phần Status và Platforms) và `docs/RELEASE_NOTES.md` | Chủ dự án |

### Trên commit đóng băng

5. Chốt commit và kiểm CI (PM). Mọi job phải `success`, gồm `cargo-deny`:

   ```sh
   git fetch origin
   SHA=$(git rev-parse origin/main); echo "$SHA"
   gh run list --repo maconsw/macon-engine --commit "$SHA" --workflow CI
   gh run view <id của lượt trên> --repo maconsw/macon-engine
   git grep -n "0\.1\.0-beta\.2" "$SHA" -- Cargo.toml Cargo.lock README.md docs/SDK.md CLAUDE.md crates/macon-engine/src/lib.rs
   ```

6. Đóng gói trên máy build (PM), so với mục 1. Số khác thì ghi vào #289:

   ```sh
   cargo package -p macon-engine --locked --allow-dirty
   cargo package -p macon-engine --locked --allow-dirty --list | wc -l
   ```

7. Kiểm tay trên Windows 11, RTX 5060 (người ngồi máy, khoảng một buổi). Ghi kết quả vào #116:

   ```sh
   git switch --detach "$SHA"
   cargo run --release -p macon-engine --example custom_frame
   cargo run --release -p macon-engine --example input
   cargo run --release -p macon-engine --example texture_window
   WGPU_BACKEND=dx12 cargo run --release -p macon-engine --example texture_window
   ```

   - Danh sách cửa sổ ở `docs/research/core-acceptance-status.md`, tỷ lệ 100/125/150/200 %.
   - Menu: `docs/SDK.md` mục 9, bước 1-6, rồi chọn từng mục của menu.
   - Phím, cuộn, Esc trong `input`: log phải có sự kiện.
   - Lệnh cửa sổ gửi từ lúc xử lý `TextureStatus`: chưa ví dụ nào làm việc này, cần một bản sửa tạm của `texture_window`.
   - Đóng cửa sổ vài lần trên Vulkan: đường đóng đổi ở #443, chưa thử trên Vulkan của Windows.
   - Nên làm, không phải điều kiện: "Tuỳ chọn cửa sổ" ở `docs/SDK.md` mục 9; clip P5 (#290).

8. Ví dụ `form` của macon-ui với đúng commit đóng băng (người ngồi máy). Thử tắt IME giữa lúc soạn, khung gợi ý, `on_change`. Chạy ở gốc macon-ui, engine nằm cạnh; lệnh này chưa chạy thử:

   ```sh
   cargo run -p macon-ui --example form --config 'patch."https://github.com/maconsw/macon-engine".macon-engine.path="../macon-engine/crates/macon-engine"'
   ```

9. Soak 8 giờ (người ngồi máy, để qua đêm; không che, không thu nhỏ, tắt chế độ ngủ). Đạt khi thoát mã 0:

   ```sh
   cargo run --release -p macon-engine --example soak_window -- --seconds 28800 --report 60 --max-fps 75 > soak-8h.log 2>&1; echo "exit $?" >> soak-8h.log
   ```

Bước 5-9 tìm ra lỗi thì sửa, chốt commit mới và làm lại từ bước 5. Có nhánh phát hành thì ở bước 5 dùng `origin/release/0.1.0-beta.2` thay `origin/main`; sửa trên `main` trước, rồi cherry-pick sang nhánh.

### Gắn tag

10. Duyệt tag và pre-release, nêu rõ SHA, trong #289 (chủ dự án).
11. Gắn tag và tạo pre-release (PM):

    ```sh
    git tag -a v0.1.0-beta.2 "$SHA" -m "macon-engine v0.1.0-beta.2 (source only)"
    git push origin v0.1.0-beta.2
    git show v0.1.0-beta.2:docs/RELEASE_NOTES.md > ../beta-notes.md
    gh release create v0.1.0-beta.2 --repo maconsw/macon-engine --verify-tag --prerelease --title "v0.1.0-beta.2" --notes-file ../beta-notes.md
    ```

12. Thử như người dùng (PM): dự án mới, dependency từ tag, dán ví dụ đầu của `README.md` vào `src/main.rs`:

    ```sh
    cargo new ../beta-check && cd ../beta-check
    cargo add macon-engine --git https://github.com/maconsw/macon-engine --tag v0.1.0-beta.2
    cargo build
    ```

### Sau khi tag

13. macon-ui (PM): `version` lên bản của nó, `rev` của `macon-engine` từ commit đang ghim sang commit được tag, `cargo update -p macon-engine`, CI xanh (gồm `cargo-deny`), rồi merge.
14. Đóng #289, tick các mục Beta của #116, chép kết quả bước 6-9 vào `docs/research/` (PM).
