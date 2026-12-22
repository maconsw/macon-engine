# ADR Q-K: các thay đổi hợp đồng của WP-BACKDROP (ADR 0019 sửa 12, ADR 0015 sửa 15)

PR tài liệu, không đổi mã. Chỉ ghi quyết định đã có; chủ dự án review trước khi merge.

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
| Q-K14 | 0015 QĐ-4 thang từ chối bước 3 (`:183`) | Không nói `R` được coi là đang dùng từ lúc nào ⇒ khung có `scene_reads` cấp `R` trước khi dựng, giữ cả khung, hạ bậc backdrop trước | `bk5` | `gpu/retained.rs:246` (`begin_frame` truyền `scene_reads` = `false`), `gpu/retained/policy.rs:417`, `gpu/admit.rs:220` (`admit_with_scene` thả `R` khi thiếu chỗ) |
| Q-K15 (C-K24) | 0019 QĐ-3 bước 4, gạch mới (`:141`) | Không nói tới gốc nhiều mẫu ⇒ đọc nền đã resolve, ghi mẫu đồng nhất trong vùng ghép; giới hạn và điều kiện xem ảnh | `bk8` | `gpu/plan.rs:677` (K13) |

Hai mục "Lịch sử" ghi "sửa 12" (0019) và "sửa 15" (0015).

Ghi chú cách đọc:

- ADR ghi `with_effects` là cửa vào. Kế hoạch 3.1 dùng `with_effect_entries` nội bộ và `with_effects` đi qua nó, nên cùng một
  phép kiểm.
- QĐ-12 vẫn ghi `backdrop_read` "sau đó kẹp vào gốc backdrop (QĐ-5)". Câu đó nay đọc theo "Biên đọc của gốc" ở QĐ-5; kế hoạch
  3.3 kẹp ở hàm đọc, không cắt vùng thu. Không sửa QĐ-12.
- ADR 0015 mục 6.1 "tạm blur 1/4 ≤ 2 MiB" chỉ nói phần blur, vẫn đúng (1.799.680 B). Không sửa.
- Q-K8 (attachment 4 mẫu `Store`/`Load` khi cắt pass) do PM quyết và không nằm trong danh sách PR ADR nên không ghi vào ADR.

## Giao điểm với hai PR ADR song song

Đọc diff của hai nhánh ngày 2026-12-22 (nhánh C lúc đó chưa commit).

| PR | Chỗ gần nhau | Trùng đoạn? |
|---|---|---|
| A, `docs/adr-0015-resident-mesh` | 0015 QĐ-4: A thêm gạch **sau** bước 6 (lưới path thả trước `R`), PR này sửa bước 3. Nội dung không trái nhau | Không |
| C, `docs/adr-qp3-physical-bytes` | 0019 mục 6: C sửa hàng **Lớp**, PR này sửa hàng **Backdrop**. 0015: C sửa QĐ-12, PR này sửa QĐ-4 | Không |
| A, B, C | Cuối mục "Lịch sử" của 0015; cả ba cùng dùng số "sửa 15" | Có, xung đột khi merge |
| B, C | Cuối mục "Lịch sử" của 0019; cả hai cùng dùng số "sửa 12" | Có, xung đột khi merge |

**Thứ tự merge đề xuất: A, B, C.** PR sau giữ cả hai dòng lịch sử và tăng số "sửa N" của mình ở mọi chỗ trong ADR. Nếu theo
thứ tự này thì PR này thành "sửa 16" ở 0015 và giữ "sửa 12" ở 0019. C đi cuối vì tiêu chí của nó áp sau #174.

## Câu hỏi cho chủ dự án

1. **ADR 0017 QĐ-9.1** ghi khi trần cứng hết chỗ thì `R` "bị thả **trước** khi engine bỏ bất kỳ primitive nào". Q-K14 giữ `R`
   trong khung có `scene_reads` và chỉ nói hạ bậc **backdrop** trước. Nếu đã hạ hết backdrop mà primitive thường vẫn thiếu
   chỗ, giữ `R` hay thả `R`? ADR 0015 QĐ-14 (pin `R`) nghiêng về giữ. PR này không sửa 0017.
2. **Q-K13** (khung đổi cỡ có `scene_reads` thử cấp `R` cỡ mới) đã quyết nhưng không nằm trong danh sách PR ADR, trong khi ADR
   0017 QĐ-9.1 ghi không tạo lại `R` trong khung có đổi cỡ. Có cần PR ADR riêng cho 0017 không?
3. **Q-K10 và Q-P3:** sau #174, target có thể dùng lại giữa các bảng nên byte vật lý thấp hơn tổng của P-K. Lúc đó hàng Backdrop
   vẫn nghiệm thu theo P-K hay chuyển sang tiêu chí byte vật lý của Q-P3? Q-K10 chỉ nói V1.
