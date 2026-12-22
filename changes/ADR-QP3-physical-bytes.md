# ADR Q-P3: tiêu chí bộ nhớ theo byte vật lý

PR tài liệu, không đổi mã. Ghi quyết định Q-P3 của chủ dự án vào ADR 0019 (mục 6) và ADR 0015 (QĐ-12), và sửa định
nghĩa `U_k` ở ADR 0019 mục 8.2 (thêm so với Q-P3, mục riêng dưới).
Mốc mã: `main` `23aa323`. Kế hoạch dùng nó, `changes/WP-LAYER-POOL.md`, đang ở PR #195 (đọc ở head `7f77d01`, chưa có
trên `main` lúc viết).

## Nguồn quyết định

PR #195, bình luận `7899091090` (2026-12-21, áp cho head `b18958f`), nguyên văn:

> Q-P3: byte vật lý bằng mô hình cấp ô trên kế hoạch SP; giữ nghĩa transient_peak_bytes là đỉnh khoảng sống;
> transient_physical_bytes pub(crate), chưa thêm API công khai. PR ADR riêng.

Số của S20 lấy từ Q-P1, cùng bình luận: "S20 21.600.000→1.080.000 B và 21→40 pass là mô hình, chưa phải số đo."

## Truy vết

Đường dẫn mã tính từ `crates/macon-engine/src/`. "Kế hoạch" là `WP-LAYER-POOL.md` ở head trên.

| Chỗ sửa | Quyết định | Kế hoạch dùng | Mã hiện hành |
|---|---|---|---|
| 0019 mục 6, hàng Lớp: tiêu chí sau #174 là byte vật lý bằng mô hình cấp ô trên kế hoạch SP | Q-P3; điều kiện của SP và số S20: Q-P1 | 3.2.2, 3.2.4, 5.1, N-P1; bước pa2b, pa3b | Chưa có `transient_physical_bytes` hay SP. Hôm nay mỗi `TargetId` một ô: `gpu/plan.rs:350-352`, `gpu/targets/book.rs:519` (`acquire` chỉ lấy ô `Idle`) |
| 0019 mục 6, cùng hàng: V1 giữ tiêu chí sửa 10 | Q-P3 trả lời câu "Tiêu chí bộ nhớ sau #174", không đổi V1; Q-L1 (sửa 10) | 5.1 (N-P1 không thay câu chữ ADR trước khi PR này merge) | `gpu/plan.rs:763-779` (đỉnh) |
| 0015 QĐ-12, gạch mới: `transient_peak_bytes` là đỉnh khoảng sống; số vật lý `pub(crate)` | Q-P3 | P-C2, 3.2.2, I-X1 | `profile.rs:351` (rustdoc đã ghi nghĩa này), `profile.rs:404`, `gpu/context.rs:456` |
| Dòng "Lịch sử" của 0019 (sửa 13) và 0015 (sửa 17) | như trên | — | — |

Định nghĩa "Σ byte các ô khác nhau mà lần thử dùng" lấy từ kế hoạch 3.2.2, không có trong lời của chủ dự án.

## Thêm so với quyết định Q-P3: `U_k` (ADR 0019 mục 8.2)

Q-P3 không nói tới `U_k`, `P_sạch`, `B_eff` hay X18. Phần dưới theo QC chéo ADR (phát hiện F2) và phán quyết của review
độc lập ngày 2026-12-22 (mục 2c). Đây không phải quyết định của chủ dự án: duyệt theo ủy quyền của chủ dự án cho Opus (2026-12-22).

| Chỗ sửa (ADR 0019) | Nội dung |
|---|---|
| 8.2, `U_k` | Tổng byte các ô vật lý khác nhau mà khung giữ lúc submit cho target hiệu ứng. Ô dùng lại chỉ tính một lần. Ô chung với viewport được tính khi có ít nhất một target hiệu ứng dùng |
| 8.2, `P_sạch` | Cùng thước đo |
| 8.2, "Áp ở đâu" | "Byte đã cấp cho khung này" cùng thước đo: dùng lại ô đã tính tốn 0 đối với `B_eff` |
| X18 | Số ví dụ chỉ đúng khi hai lớp không dùng chung ô. Kỳ vọng vẫn tính từ `U_k` của bản ghi khung |

Lý do, đối chiếu với mã (`main` `23aa323`):

- `FramePlan::validate` (`gpu/plan.rs`) cộng byte ở pass dùng đầu và trừ sau pass dùng cuối. Test
  `peak_counts_only_overlapping_lifetimes` (`gpu/plan/tests.rs:203`): hai target rời nhau cho đỉnh bằng target lớn hơn.
- Ô chỉ rời `InUse` ở `PoolBook::end_frame` (`gpu/targets/book.rs:688`), nên lúc submit khung giữ cả hai ô.
- Viewport và lớp cùng mô tả nên dùng chung ô được (`gpu/targets/book.rs:184`, rustdoc của `Layer`).
- Mô hình A.1 của kế hoạch, S10x2: trước tái dùng ô đỉnh 4.920.000 B, giữ 6.000.000 B; sau A1 cả hai là 4.920.000 B.
  Vậy độ lệch có từ trước #174.

Chưa có lỗi chạy thật: `main` chưa cấp target lớp và chưa có `B_eff`.

Việc còn lại: `changes/WP-LAYER.md` mục 3.11 cũng ghi "cùng nguồn với `transient_peak_bytes`"; sửa ở PR tài liệu khác,
trước bước b10. Kế hoạch WP-LAYER-POOL (mục 9, phép so theo byte giữ chỗ logic) phải theo thước đo này trước khi `B_eff`
chạy cùng SP.

## Giao điểm

Thứ tự merge: #206, #208, #207 (PR này). Số "sửa" theo thứ tự đó: ADR 0015 lấy **17** (#206 là 15, #208 là 16); ADR 0019
lấy **13** (#208 là 12). Khi merge, các dòng "Lịch sử" cùng vị trí giữ cả, theo thứ tự số. PR #195 không cần merge trước,
nhưng `changes/WP-LAYER-POOL.md` chỉ có trên `main` sau khi #195 merge.

## Đối chiếu ADR khác

- 0015 QĐ-4 (kế toán theo tổng vật lý đang giữ) và QĐ-14 (pin cả khung): khớp, không sửa.
- 0015 mục 4.2 ("đỉnh nhóm Khung của khung gần nhất"): không mâu thuẫn với gạch mới, không sửa.
- 0013, 0014, 0016, 0017, 0018: không nhắc `transient_peak_bytes`, `U_k` hay byte vật lý của pool; không sửa.
