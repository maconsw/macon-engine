# ADR Q-P3: tiêu chí bộ nhớ theo byte vật lý

PR tài liệu, không đổi mã. Ghi quyết định Q-P3 của chủ dự án vào ADR 0019 (mục 6) và ADR 0015 (QĐ-12). Mốc mã:
`main` `23aa323`. Kế hoạch dùng nó, `changes/WP-LAYER-POOL.md`, đang ở PR #195 (đọc ở head `7f77d01`, chưa có trên
`main` lúc viết).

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
| Dòng "Lịch sử" của 0019 (sửa 12) và 0015 (sửa 15) | như trên | — | — |

Định nghĩa "Σ byte các ô khác nhau mà lần thử dùng" lấy từ kế hoạch 3.2.2, không có trong lời của chủ dự án.

## Kiểm `U_k` (ADR 0019 mục 8.2): chưa sửa ADR

8.2 lấy `U_k` "cùng nguồn với `transient_peak_bytes`" và viết "lúc submit khung giữ đúng đỉnh của nó". Đối chiếu với mã
và kế hoạch, câu này **không đúng khi có hai target có khoảng sống rời nhau**:

- Đỉnh cộng byte ở pass dùng đầu và trừ sau pass dùng cuối (`gpu/plan.rs:763-779`), nên target đã hết khoảng sống không
  còn được tính. Test `peak_counts_only_overlapping_lifetimes` (`gpu/plan/tests.rs:203`) khẳng định: hai target rời nhau
  cho đỉnh bằng target **lớn hơn**, không phải tổng.
- Ô chỉ rời `InUse` ở `end_frame` (`gpu/targets/book.rs:688`), nên tới lúc submit khung vẫn giữ **cả hai** ô.
- Mô hình A.1 của kế hoạch, cảnh S10x2 (10 lớp, mỗi lớp một lớp con), một pass mỗi cha:

| Trạng thái | Đỉnh khoảng sống (B) | Byte ô giữ lúc submit (B) |
|---|---|---|
| Trước tái dùng (mỗi target một ô) | 4.920.000 | 6.000.000 |
| Sau A1 (tái dùng ô) | 4.920.000 | 4.920.000 |

Vậy độ lệch **không** do tái dùng target sinh ra: với lớp lồng, nó có ngay từ trước #174, còn A1 làm hai số gần nhau hơn.
P-C10 của kế hoạch viết "hôm nay hai số bằng nhau" là so với Σ target logic, không phải với đỉnh. Hôm nay chưa có lỗi
chạy thật: bộ vẽ trên `main` chưa cấp target lớp (`TargetKind::Layer`, `gpu/targets/book.rs:184`) và chưa có `B_eff`.
Ngoài ra `transient_peak_bytes` gồm cả viewport và attachment nhiều mẫu, còn `U_k` chỉ gồm `EffectTransient`.

## Câu hỏi cho chủ dự án

**1. Sửa định nghĩa `U_k` ở 8.2?** Đây là đổi định nghĩa và chưa có quyết định, nên PR này không sửa. Câu đề xuất, thay
phần "byte `EffectTransient` … đúng đỉnh của nó)":

> `U_k` = Σ byte các ô vật lý khác nhau thuộc `EffectTransient` nhóm Khung mà khung k giữ lúc submit, lấy từ **bản ghi
> khung k** (không lấy từ `transient_peak_bytes`, vốn là đỉnh khoảng sống).

Khuyến nghị: đồng ý, trước bước b10 của WP-LAYER (bước cài `B_eff`). Giữ định nghĩa cũ thì `U_k` có thể nhỏ hơn byte
thật, và `B_eff` sau OOM bị hạ quá tay.

**2. Nếu đồng ý câu 1, `B_eff` so với byte nào khi lập kế hoạch?** Kế hoạch (mục 9) giữ phép so theo byte **giữ chỗ
logic**, trong khi `U_k` và sàn `P_sạch` thành byte **vật lý**. Hai thước đo khác nhau có thể phá sàn "không thấp hơn nhu
cầu của khung đã trình bày". Ví dụ tính trên giấy với S20 sau SP: khung sạch có `P_sạch` = 1.080.000 B. Nếu một khung cùng
nhu cầu bị OOM thì `B_eff` = 1.080.000 B, và khung kế cần giữ chỗ 21.600.000 B nên chỉ nhận được 1 trong 20 lớp, dù
khung sạch đã vẽ đủ 20. Khuyến nghị: PM chốt cách so cùng một thước đo trong kế hoạch trước khi `B_eff` chạy cùng SP.

**3. Một ô dùng cho nhiều loại target thì tính vào `U_k` thế nào?** Viewport và lớp có cùng mô tả nên dùng chung ô được
(`gpu/targets/book.rs:184`, rustdoc của `Layer`). Sau A1 điều này có thể xảy ra trong một khung. Kế hoạch cũng viết `U_k`
"bằng `transient_physical_bytes`", nhưng số đó gồm cả viewport và attachment. Khuyến nghị: tính ô vào `U_k` nếu ít nhất
một target `EffectTransient` của khung dùng nó.

## Giao điểm

Lúc viết, đã đối chiếu diff đang làm của A; nhánh B chưa có thay đổi nào so với `main`, nên hàng B theo phạm vi được giao.

| PR | Chỗ có thể chạm chung | Xử lý |
|---|---|---|
| A: ADR 0015 QĐ-3, mesh GPU thường trú | 0015 "Lịch sử": **trùng** vị trí cuối danh sách và số "sửa 15". Phần thân không trùng: A sửa mục 2, QĐ-3, QĐ-4, QĐ-5; PR này sửa QĐ-12 | PR merge sau giữ cả hai dòng và lấy số kế tiếp |
| B: ADR Q-K, WP-BACKDROP | 0019 "Lịch sử" (có thể cùng số "sửa 12"); mục 6 cùng bảng, khác hàng (PR này chỉ sửa hàng Lớp); 0015 "Lịch sử" nếu B sửa 0015 | như trên |

Đổi số "sửa" thì phải đổi cả chỗ nhắc trong thân: 0019 mục 6 hàng Lớp, 0015 QĐ-12, và dòng Lịch sử sửa 12 của 0019 (nhắc
"0015 sửa 15"). Ba PR độc lập về nội dung. Thứ tự đề xuất, giống đề xuất của A: A, B, C (PR này). PR #195 không cần merge trước, nhưng
`changes/WP-LAYER-POOL.md` chỉ có trên `main` sau khi #195 merge.

## Đối chiếu ADR khác

- 0015 QĐ-4 (kế toán theo tổng vật lý đang giữ) và QĐ-14 (pin cả khung): khớp, không sửa.
- 0015 mục 4.2 ("đỉnh nhóm Khung của khung gần nhất"): không mâu thuẫn với gạch mới, không sửa.
- 0013, 0014, 0016, 0017, 0018: không nhắc `transient_peak_bytes`, `U_k` hay byte vật lý của pool; không sửa.
