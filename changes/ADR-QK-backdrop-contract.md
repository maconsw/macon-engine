# ADR Q-K: các thay đổi hợp đồng của WP-BACKDROP (ADR 0019 sửa 12, ADR 0015 sửa 16, ADR 0017)

## Mô tả PR

PR tài liệu, không đổi mã. Ghi các quyết định đã có cho WP-BACKDROP vào hợp đồng, trước khi cài bước tương ứng.

- **ADR 0019** (sửa 12): Q-K2, K3, K4, K5, K7, K10, K15.
- **ADR 0015** (sửa 16): Q-K14, thang từ chối QĐ-4 bước 3 và ngoại lệ ở QĐ-15: khung có pass đọc cảnh ưu tiên `R`, giữ
  `R` đã cấp, hạ bậc backdrop trước, không vượt trần cứng, thiếu `R` thì dùng phương án lùi.
- **ADR 0017** (Lịch sử ngày 2026-12-22): Q-K13 (khung đổi cỡ có pass đọc cảnh thử cấp `R` cỡ mới) và ngoại lệ Q-K14 cho
  thứ tự thả `R`. Chỉ áp cho khung có pass đọc cảnh.
- **`changes/WP-BACKDROP.md`:** giới hạn giữ `R`, ba test ở `bk5`, ghi chú Q-K13.
- **Phần thêm so với Q-K14** (quyết định không nói tới): chỉ giữ `R` khi còn backdrop đọc nó; hết thì dựng lại một lần
  không `R`; chống dao động theo `budget_generation`/`T_RETRY`; thay đổi do chính việc thả `R` không tính; ngoại lệ ở
  QĐ-15. Opus duyệt theo ủy quyền của chủ dự án (2026-12-22). Chi tiết ở mục "Phần thêm ngoài lời quyết định".
- **Q-K13 không nằm trong danh sách PR ADR gốc.** Nó được thêm vì thiếu nó thì Q-K14 trái ADR 0017.

**Nguồn:** `changes/WP-BACKDROP.md` 8.2 (cột "Quyết định"), 5.1 (1), NK-9; PR #194, bình luận `7899091975`
(2026-12-21, head `aba01adb`): "Tạo PR ADR cho các thay đổi Q-K2/3/4/5/7/10/14/15, không triển khai bước có hợp đồng mới
trước ADR tương ứng". Q-K2, K3, K4, K5, K10, K14, K15 do chủ dự án quyết 2026-12-21. Q-K7 do **PM** quyết 2026-12-20; cùng
bình luận trên ghi "Giữ Q-K7/8/9/11/12 đã quyết" và đưa Q-K7 vào danh sách PR ADR.

## Bảng truy vết

Số dòng ADR là số sau khi sửa. Mã tra bằng Strix ở `23aa323`. `Effect`, `BackdropFilter`, `with_effects` chưa có trong mã
(`EffectSlot` là enum rỗng giữ chỗ, `display_list/layer.rs:78`), nên phần lớn hàng chưa có mã phải đổi. Đường dẫn mã tính từ
`crates/macon-engine/src/`.

| Quyết định | Chỗ sửa trong ADR | Trước đây ⇒ nay | Bước chờ ADR | Mã hiện hành liên quan |
|---|---|---|---|---|
| Q-K2 (C-K13) | 0019 QĐ-5 "Màu lùi" (`:186`), QĐ-9 bảng 1 (`:264`, hàng mới `:265`), 4.4 `effective_fallback` (`:576`) | Kẹp màu, giá trị để WP-BACKDROP chốt ⇒ `tint` hoặc RGB `fallback` không hữu hạn trả `InvalidEffect`; alpha `fallback` luôn về 1 | `bk2` | `error.rs:70` (`InvalidEffect` đã có); chưa có `BackdropFilter` |
| Q-K3 (C-K14) | 0019 4.1 (`:377`), 4.4 (`:572`) | Không có miền ⇒ NaN về 1, âm về 0, trần tạm `MAX_BACKDROP_GAIN` = 4, chốt sau M-V3 | `bk2` | chưa có |
| Q-K4 (C-K12) | 0019 QĐ-5 gạch mới (`:189`), QĐ-7 trỏ về đó (`:229`) | Không định nghĩa ⇒ kẹp cạnh vào `G_P`; trong `G_P` mà ngoài `T_P` đọc 0 | `bk1` | chưa có |
| Q-K5 (C-K5) | 0019 QĐ-5 "Trần" (`:192`) | Đếm backdrop chạy thật ⇒ hạng tiền tố, backdrop đủ điều kiện, xếp trước ngân sách, không nhường chỗ | `bk3` | chưa có |
| Q-K7 (C-K1) | 0019 QĐ-3 bước 1 (`:124`), bước 4 (`:140`), số target (`:143`), QĐ-5 "Đọc gốc" (`:188`), X19 (c) (`:731`) | Gốc không phải `R` chép vùng thu và dùng làm `B̂` ⇒ đọc thẳng gốc; `B̂` luôn là bản chép hộp hình | `bk3` | `gpu/plan.rs:58` (`PassWork::Copy`), `:616` (K3), `:686` (K8); `gpu/targets/book.rs:109` (`TargetDesc::viewport` chưa có usage `COPY_SRC`) |
| Q-K10 (C-K3, C-K4, C-K22) | 0019 mục 6 hàng Backdrop (`:680`) | Tạm ≤ 2 MiB ngoài `R` ⇒ byte bằng đúng mô hình P-K, gồm `B̂`; số ms giữ nguyên, nghiệm thu bằng RTX | `bk3` | chưa có |
| Q-K14 | 0015 QĐ-4 thang từ chối bước 3 (`:184` sau khi #206 merge), QĐ-15 "Điều kiện thử lại"; 0017 QĐ-9.1, QĐ-9.2, QĐ-12.3 | Không nói `R` được coi là đang dùng từ lúc nào ⇒ khung có `scene_reads` cấp `R` trước khi dựng, giữ khi còn backdrop đọc nó, hạ bậc backdrop trước | `bk5` | `gpu/retained.rs:246` (`begin_frame` truyền `scene_reads` = `false`), `gpu/retained/policy.rs:417`, `gpu/admit.rs:220` (`admit_with_scene` thả `R` khi thiếu chỗ) |
| Q-K15 (C-K24) | 0019 QĐ-3 bước 4, gạch mới (`:141`) | Không nói tới gốc nhiều mẫu ⇒ đọc nền đã resolve, ghi mẫu đồng nhất trong vùng ghép; giới hạn và điều kiện xem ảnh | `bk8` | `gpu/plan.rs:677` (K13) |
| Q-K13 (C-K20) | 0017 bảng "bỏ `R`", mã giả QĐ-9.2, QĐ-12.3, E-D5 (thêm một gạch ở "Quay lại dùng `R`") | Khung đổi cỡ có `R` Vắng đi D ⇒ khung có `scene_reads` thử cấp `R` cỡ mới, thiếu thì D và phương án lùi; không chờ GPU, không làm nặng #154 | `bk5`, `gl6` | `gpu/retained/policy.rs:439` (`select` trả `Resizing`), `:414` (`begin_frame` thả `R` khi đổi cỡ) |

Mục "Lịch sử" ghi "sửa 12" (0019), "sửa 16" (0015) và một gạch ngày 2026-12-22 (0017, không đánh số).

Ghi chú cách đọc:

- ADR ghi `with_effects` là cửa vào. Kế hoạch 3.1 dùng `with_effect_entries` nội bộ và `with_effects` đi qua nó, nên cùng một
  phép kiểm.
- QĐ-12 vẫn ghi `backdrop_read` "sau đó kẹp vào gốc backdrop (QĐ-5)". Câu đó nay đọc theo "Biên đọc của gốc" ở QĐ-5; kế hoạch
  3.3 kẹp ở hàm đọc, không cắt vùng thu. Không sửa QĐ-12.
- ADR 0015 mục 6.1 "tạm blur 1/4 ≤ 2 MiB" chỉ nói phần blur, vẫn đúng (1.799.680 B). Không sửa.
- Q-K8 (attachment 4 mẫu `Store`/`Load` khi cắt pass) do PM quyết và không nằm trong danh sách PR ADR nên không ghi vào ADR.

## Phần thêm ngoài lời quyết định

Q-K13 **không** nằm trong danh sách PR ADR của chủ dự án (`changes/WP-BACKDROP.md` 5.1 (1)). Nó được thêm vào PR này vì
thiếu nó thì câu Q-K14 trái ADR 0017.

Lời quyết định Q-K14: "ưu tiên R cho scene_reads, giữ R đã cấp trong khung, hạ bậc backdrop trước; không vượt hard cap,
thiếu R thì fallback". Những điểm sau **không** có trong lời đó. Chúng đến từ khuyến nghị QC chéo ba PR ADR và phán quyết
độc lập ngày 2026-12-22; Opus duyệt theo ủy quyền của chủ dự án (2026-12-22):

1. **Giới hạn chữ "giữ R".** `R` chỉ được giữ khi còn backdrop gốc `R` đọc nó. Hết thì dựng lại một lần không `R` (đường D)
   trước khi bỏ primitive. Giữ `R` vô điều kiện thì offscreen có thể trả `Error::Budget` chỉ vì có backdrop.
2. **Trần dựng lại.** Lượt đó là lượt duy nhất của QĐ-14; đã dùng hoặc vẫn thiếu thì bỏ primitive và đếm như hôm nay.
3. **Chống dao động.** Sau khi lùi chỉ cấp `R` lại khi `budget_generation` đổi hoặc tới `T_RETRY` (QĐ-15). Điểm này đè lên
   hàng `a > 0` của bảng QĐ-15 và câu "mỗi khung hỏi lại" của ADR 0017 QĐ-9.2, chỉ cho ca đã lùi.
4. **Chi tiết do người soạn thêm để điểm 3 có tác dụng.** QĐ-15 tính "`R` về/đi" là đổi `budget_generation`. Vì vậy ADR ghi
   thay đổi do chính lần lùi không tính; nếu tính thì khung kế cấp lại ngay.
5. **Phạm vi của "backdrop đọc nó".** Backdrop lồng không đọc `R` (ADR 0019 QĐ-5), nên khung chỉ có backdrop lồng cũng thả
   `R` được bằng lượt dựng lại đó.

F3 (câu Q-K5) không thêm quyết định: "không phụ thuộc ngân sách" nói quá, vì điều kiện "gốc có target" vẫn tuỳ việc `R` có
được cấp hay không. Nay ghi "không phụ thuộc kết quả thang ngân sách của các backdrop đã xếp hạng".

Ba điểm 1–3 cần test ở `bk5` (đã ghi vào `changes/WP-BACKDROP.md`). Mã hiện hành chưa có phần nào: `begin_frame` truyền
`scene_reads = false`.

## Giao điểm với hai PR ADR song song

Đọc diff của hai nhánh ngày 2026-12-22 (nhánh C lúc đó chưa commit).

| PR | Chỗ gần nhau | Trùng đoạn? |
|---|---|---|
| A, `docs/adr-0015-resident-mesh` | 0015 QĐ-4: A thêm gạch **sau** bước 6 (lưới path thả trước `R`), PR này sửa bước 3. Nội dung không trái nhau | Không |
| C, `docs/adr-qp3-physical-bytes` | 0019 mục 6: C sửa hàng **Lớp**, PR này sửa hàng **Backdrop**. 0015: C sửa QĐ-12, PR này sửa QĐ-4 | Không |
| A, B, C | Cuối mục "Lịch sử" của 0015; cả ba cùng dùng số "sửa 15" | Có, xung đột khi merge |
| B, C | Cuối mục "Lịch sử" của 0019; cả hai cùng dùng số "sửa 12" | Có, xung đột khi merge |

**Thứ tự merge: A (#206), B (PR này, #208), C (#207).** PR sau giữ cả hai dòng lịch sử. PR này đã đánh số theo thứ tự đó:
"sửa 16" ở 0015, "sửa 12" ở 0019. Trước khi #206 merge, 0015 thiếu "sửa 15" trên nhánh này; đó là chủ ý. Khi gộp, cuối
"Lịch sử" của 0015 xung đột: giữ cả hai dòng, dòng của #206 trước.

## Câu hỏi cho chủ dự án

1. **Q-K10 và Q-P3:** sau #174, target có thể dùng lại giữa các bảng nên byte vật lý thấp hơn tổng của P-K. Lúc đó hàng Backdrop
   vẫn nghiệm thu theo P-K hay chuyển sang tiêu chí byte vật lý của Q-P3? Q-K10 chỉ nói V1.
