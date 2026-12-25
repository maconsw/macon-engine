# ISSUE-460: font có glyph ghép lồng nhau làm treo

Kết luận: treo được, đã chặn. Mã ở `crates/macon-engine/src/text/nesting.rs`.

## 1. Bằng chứng

Font dựng trong test: mỗi tầng là một glyph ghép gồm hai lần tầng dưới. Đo thời gian `TextSystem::rasterize` của một glyph trên mã chưa
sửa (`c67c0479`), bản dựng test không tối ưu, laptop, 2026-12-25. Hạn mỗi ca là 8 giây.

| Số tầng | Cỡ font | Lá là ô vuông | Lá rỗng |
|---|---|---|---|
| 8 | 1108 byte | 3 ms | 1 ms |
| 12 | 1212 byte | 51 ms | 17 ms |
| 16 | 1316 byte | 165 ms | 258 ms |
| 20 | 1420 byte | 2,7 s | 4,4 s |
| 22 | 1472 byte | quá 8 s | chưa đo |
| 32 | 1732 byte | quá 8 s | chưa đo |

Thêm bốn tầng thì lâu hơn khoảng 16 lần, đúng với số lượt đi 2^n. Suy ra 32 tầng cần cỡ vài giờ ở bản dựng này; mười thành phần mỗi tầng
thì không bao giờ xong. Dàn chữ và đo chữ của cùng font mất dưới 1 ms ở mọi số tầng.

Vì sao: `skrifa` chỉ chặn độ sâu (32), và chỉ kiểm số điểm (65535) sau khi đã đi hết cây. Lá rỗng không có điểm nào nên không bao giờ
chạm giới hạn đó.

Issue viết `skrifa` 0.40. Đường vẽ chữ của `main` thật ra dùng 0.44 (qua swash 0.2.10); 0.40 là bản của cosmic-text. Hai bản đi cây
giống nhau.

## 2. Các đường tới cây ghép

| Đường | Lồng nhau? | Xử lý |
|---|---|---|
| Nét của glyph được vẽ (có và không hinting) | Có | Đếm trước, quá trần thì để trống |
| Lớp COLR v0 | Có, mỗi lớp một cây | Đếm chung mọi lớp |
| Glyph mẫu của hinting tự động (font không có mã hinting) | Có: vẽ `B` lành vẫn đi cây của `o` | Xét cả font một lần; có glyph quá trần thì tắt hinting cho font đó |
| Bảng VARC (bản nháp của chuẩn) | Có | Không đọc được thành phần qua API đang có, nên từ chối mọi glyph của bảng, trên cả nền `glyf` lẫn CFF; font CFF có bảng này thì tắt hinting |
| Đo chữ (harfrust, bề rộng theo `gvar`) | Không: chỉ theo một thành phần mỗi tầng | Không cần |
| `get_outline_commands` (path từ chữ) | Có | Engine không gọi |
| Chương trình con CFF | Có, sâu 10, không có trần số lệnh | Chặn sau, ở issue #466 (`changes/ISSUE-466.md`) |

## 3. Giới hạn

- 4096 bước cho một glyph được vẽ. Mỗi lượt thăm một bước, mỗi mục trong danh sách thành phần một bước, mỗi chương trình hinting 32 bước
  (`skrifa` cho mỗi chương trình tới một triệu lệnh), mỗi 64 byte `gvar` một bước.
- 65535 điểm cho một glyph được vẽ. Trước đây `skrifa` xin bộ đệm theo tổng số điểm rồi mới kiểm; font khai khống có thể đòi nhiều GB.
- Xét cả font cho hinting tự động: 4 triệu bước.

Font thật ở rất xa các trần này. Quét 220 mặt font (font của Windows trên máy dev và font test), nhiều nhất một glyph: 28 lượt thăm, sâu
4, 9 chương trình hinting, 1610 điểm. Một emoji COLR v0 của Segoe UI Emoji: 214 lượt kể cả glyph gốc, 2387 điểm, không có chương trình hinting. Tính
theo bước (đơn vị của trần 4096), cao nhất là 307, tức còn dư khoảng 13 lần. Không mặt nào có bảng VARC.

Glyph bị từ chối được nhớ theo (mặt font, glyph), nên cỡ chữ khác không phải đi lại. Glyph lành không cần nhớ: atlas đã giữ ảnh.

**Chi phí với font thường.** Đếm lệnh máy bằng ptrace, bản release, home1, chữ 16 px, mã đã nóng:

| Glyph | Lệnh của phần kiểm | Lệnh của cả `rasterize` | Tỉ lệ |
|---|---|---|---|
| `a` (Be Vietnam Pro, có mã hinting) | 1819 | 387190 | 0,5 % |
| `ế` (Be Vietnam Pro) | 1819 | 703821 | 0,3 % |
| `ش` (Arabic) | 1725 | 60382 | 2,9 % |
| `m` (Mono, hinting tự động, hình rất đơn giản) | 1633 | 23948 | 6,8 % |
| COLR v0, hai lớp | 2013 | 59940 | 3,4 % |

Phần này chỉ chạy khi glyph chưa có trong atlas; khung vẽ lại glyph cũ không tốn thêm lệnh nào. Font dùng hinting tự động tốn thêm một
lần xét cả font: 14 nghìn lệnh cho font 96 glyph, tức khoảng 150 lệnh mỗi glyph. Font 20 nghìn glyph thì suy ra khoảng 3 triệu lệnh, một lần.

**Đột biến.** Bỏ từng phần (cả bộ chặn, lớp màu, xét cả font, trần điểm, giá chương trình hinting, phần công chung giữa các lớp) thì test đỏ
trong hạn, 6 trên 6.

## 4. Ghép với PR #437 (COLR v1)

PR #437 lấy nét glyph ở `Recorder::push_clip_glyph` bằng `self.outlines.get(glyph_id)`, không qua swash, nên đường đó chưa được chặn.
Hàm kiểm ở đây dùng chung được:

1. Trong `colr::record`: `let nesting = nesting::Outlines::new(font);` và `let work = nesting::Work::new();`, giữ cả hai trong `Recorder`.
2. Đầu `push_clip_glyph`, trước `self.outlines.get(..)`: gọi `nesting.spend(glyph_id, &mut work)`; lỗi thì đặt `self.failed = true` rồi
   trả về. `colr::render` trả `None`, tức `Raster::Unsupported`. `nesting` là `None` (font không có `glyf`) thì bỏ qua bước này.
3. Giữ MỘT `Work` cho cả glyph màu: cây paint được đi tới 16384 bước, mỗi bước có thể là một `push_clip_glyph`.
4. `raster.rs` xung đột ở đầu `rasterize`: giữ dòng `admit_nesting` đứng trước `get_image_uncached`.

Chưa thử ghép thật.

## 5. Còn hở

Đã xử lý ở `changes/ISSUE-466.md`. Phần dưới là hiện trạng lúc viết.

Nét CFF (`.otf`): chương trình con gọi nhau được 10 tầng và `read-fonts` 0.41 không có trần số lệnh, nên về lý thuyết một font CFF nhỏ cũng
làm treo được. Mới đọc mã, chưa dựng font. Issue này chỉ nói về `glyf`; phần CFF theo dõi ở issue #466.
