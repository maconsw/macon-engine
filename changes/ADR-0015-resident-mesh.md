# ADR 0015 sửa 15: lưới path thường trú trên GPU

PR chỉ có tài liệu: ghi vào ADR 0015 nguyên tắc chủ dự án đã duyệt cho kho lưới path thường trú trên GPU
(WP-PATH-PERF2, bước f4). Không có mã, không thêm API công khai. Chủ dự án review diff trước khi merge.

Số dòng `0015:N` dưới đây là của văn bản **sau** sửa 15. Số dòng mã và `WP-PATH-PERF2.md:N` là của `main` `23aa323`.

## 1. Nguồn quyết định

| Mã | Nguồn | Nội dung dùng ở đây |
|---|---|---|
| N1 | PR #193, bình luận 7916548559 (2026-12-21) | "ADR 0015: duyệt nguyên tắc thêm hàng GPU resident mesh riêng (không nhập cache CPU/GpuLayer), trần nội bộ 8 MiB, CacheKind::Other chỉ báo, hard cap tính held+reserved+pending_release đúng một lần, thả mục rảnh trước R/primitive, khi không đủ dùng đường streamed, không đợi GPU cửa sổ, ghi các điểm device lost/pressure và đổi sổ. Cần PR ADR riêng sửa QĐ-3 và phần liên quan, mình review diff trước merge; f4 chưa được triển khai trước ADR." |
| N2 | PR #193, bình luận 7899091469 (2026-12-21), Q-F1 | Byte đang giữ lẫn chờ trả tính vào trần cứng; thả được trước `R` và trước khi bỏ primitive; "cấm vượt trần/đợi GPU trên đường cửa sổ. 8 MiB chỉ là trần nội bộ ban đầu." |
| N3 | PR #193, bình luận 7932811310 (2026-12-22) | "f4 vẫn chờ ADR 0015 riêng và các test resident/MSAA/byte đúng đã duyệt"; cho phép merge kế hoạch |
| K | `changes/WP-PATH-PERF2.md` (merge qua PR #193) | Chi tiết của nguyên tắc: C-F1 (`:73`), 3.1 mục 2, I-F4 (`:878`), I-F10 (`:940`), I-F12 (`:1032`), 8.2 |

## 2. Bảng truy vết

| Dòng ADR | Nội dung sửa | Quyết định | Kế hoạch dùng | Mã hiện hành bị ảnh hưởng (ở f4) |
|---|---|---|---|---|
| `0015:94` (nguyên tắc 3) | Ngoại lệ: chịu trần cứng và trần nội bộ, không chịu hạn mức `GpuLayer` | N1 "không nhập cache CPU/GpuLayer" | C-F1 | `memory/mod.rs:61` (`CacheKind`) |
| `0015:139` (hàng mới QĐ-3) | Loại, vòng đời, trần cứng, 8 MiB, `CacheKind::Other`, khi thiếu chỗ | N1, N2 | C-F1, Q-F1, I-F4 (a), (b) | `gpu/context.rs:706` (`gpu_bytes_held`), `gpu/context.rs:734` (`texture_budget`), `resource/mod.rs:189` |
| `0015:188` (thang QĐ-4) | Mục rảnh GPU đã xong được thả sau ô rảnh của pool, trước `R` và trước khi bỏ primitive; không đợi GPU trên cửa sổ; không hoàn tác | N1, N2; vị trí sau ô rảnh của pool: K 3.1 mục 2 "Sổ và ngân sách"; không hoàn tác: I-F4 (b) | I-F4, I-F10 (c) | `gpu/draw.rs:1730` (`instance_fits`), `gpu/admit.rs:220` (`admit_with_scene`) |
| `0015:195` (QĐ-4, `MemoryLedger`) | `CacheKind::Other` chỉ để báo; byte báo gồm phần chờ trả | N1; phần chờ trả: I-F12 (f) | 3.1 mục 2 "Sổ và ngân sách" | `gpu/path.rs:964` (`PathState::report`, khuôn đăng ký lười) |
| `0015:225` (QĐ-5) | Mất device, áp lực `Low`/`Hidden`, đổi sổ | N1 "ghi các điểm device lost/pressure và đổi sổ"; chi tiết theo K | 3.1 mục 2 ("Mất device", "Áp lực bộ nhớ", "Đổi sổ"), I-F12 (b), (f) | `gpu/context.rs:545` (`attach_memory`) |
| `0015:722` (Lịch sử) | Dòng "sửa 15" | — | — | — |

Đường dẫn mã nằm trong `crates/macon-engine/src/`. Kho (`gpu/path_store.rs`) chưa có trong mã.

QĐ-12 của ADR 0015 không sửa: kế hoạch không dẫn QĐ-12 của ADR này. Bảng chỉ mục `docs/adr/README.md` không đổi.
README đó cũng ghi "ADR đã chấp nhận không sửa lại ý nghĩa"; ở đây sửa tại chỗ vì N1 yêu cầu "PR ADR riêng sửa QĐ-3".

## 3. Điều kiện gỡ chặn f4

f4 của WP-PATH-PERF2 chỉ được gỡ chặn khi có **cả hai**:

1. PR này đã merge sau khi chủ dự án review diff;
2. test resident/MSAA/byte đã duyệt (N3) có trong WP: hai test f4 đã ghi; `Off`/`X4`/`Auto` ở khung trước và sau
   promotion; resident cùng streamed; ca cull, rỗng, bị từ chối; layer và viewport lồng khi có đường tương ứng; ảnh giống
   từng byte khi cùng quyết định vẽ; đúng samples, resolve, draw; không bỏ lượt (N1; K 8.2 "Duyệt hướng fix8").

Các phụ thuộc khác của f4 ở mục 5 của kế hoạch (f3 đã merge) giữ nguyên.

## 4. Kiểm số

| Số trong ADR | Nguồn | Khớp |
|---|---|---|
| 8 MiB, "ban đầu" | N1 "trần nội bộ 8 MiB"; N2 "8 MiB chỉ là trần nội bộ ban đầu"; K Q-F8 (`PATH_GPU_BYTES` = 8 MiB, chốt bằng số đo f7) | Có |
| `held + reserved + pending_release` | N1; cùng định nghĩa `used` của QĐ-4 | Có |

Sửa 15 không trích số byte, MiB hay ms nào khác.

Đối chiếu với các ADR khác:

- **0013**: byte chờ trả vẫn tính vào ngân sách tới khi GPU xong; cùng nguyên tắc.
- **0014**: 9.4 H3 và 9.5 cùng nguyên tắc chờ trả. Trên device đã mất, 9.5 cũng xoá khoản chờ mà không đợi callback.
- **0017**: QĐ-12 định nghĩa `Other` là "chỉ ghi nhận"; `GpuLayer` chỉ gồm texture. QĐ-12.3 bước 4 đặt thứ tự ô rảnh của
  pool, cache lớp, `R`, primitive; mục rảnh của kho chen trước `R` và không đảo thứ tự cũ. Không phải sửa 0017.
- **0018**: QĐ-9 mục 6 nói về `EffectTransient`; không giao.
- **0019**: `B_eff` chỉ áp `EffectTransient` nhóm Khung; không giao.

## 5. Giao điểm với hai PR ADR song song

Lúc viết, nhánh của hai PR kia chưa có thay đổi nào trong `docs/adr/`. Bảng dựa trên phạm vi ghi trong kế hoạch của chúng.

| PR | Chỗ có thể chạm | Xử lý |
|---|---|---|
| B, Q-K (WP-BACKDROP) | Q-K14 sửa bước 3 của thang QĐ-4 (không bỏ `R` trong khung có `scene_reads`); Q-K15 có thể chạm hàng `MsaaAttachment` của QĐ-3 | Sửa 15 không chạm bước 3 hay hàng đó. Hai quy tắc cùng đúng: mục rảnh của kho vẫn thả trước; `R` thì theo Q-K14 |
| C, Q-P3 (WP-LAYER-POOL) | ADR 0019 mục 6 | PR này không sửa 0019 |
| B và C | Số thứ tự "sửa N" ở mục Lịch sử của 0015, nếu họ sửa tệp này | PR merge sau lấy số kế tiếp |

Thứ tự merge đề xuất: A (PR này), rồi B, rồi C. A nhỏ nhất và không phụ thuộc hai PR kia. Thứ tự khác vẫn được; PR sau
chỉ phải sửa số "sửa N" và số dòng trích dẫn.

Sửa 15 thêm dòng vào 0015, nên các chỗ dẫn `0015:N` trong kế hoạch cũ trôi 1 dòng (từ `:139`) đến 5 dòng (cuối tệp). Ví dụ
`0015:167` mà WP-PATH-PERF2 dẫn nay là `0015:168`. PR này không sửa các kế hoạch đó.

## 6. Câu hỏi cho chủ dự án

Các điểm sau chưa có quyết định, nên không ghi vào ADR.

1. **Thứ tự so với `LayerCache`** (bước 2 của thang QĐ-4). N1 chỉ nói "trước R/primitive"; kế hoạch không nhắc
   `LayerCache`. Đề xuất: thả lưới thường trú trước `LayerCache`. Có thể để tới khi cache lớp có mã.
2. **Ghim.** QĐ-14 đòi mọi hàm đuổi nhận `&FramePins` hoặc bộ lọc `Evictable` dẫn xuất từ nó; kế hoạch dùng tập ghim riêng
   của kho. Đề xuất: f4 theo QĐ-14, không thêm ngoại lệ.
3. **Sổ.** Byte của kho vào `ResourceLedger` với một `ResourceKind` riêng, hay cộng vào `Gpu::gpu_bytes_held` như pool target
   hiện nay? Đề xuất: như pool ở f4, rồi chuyển vào `ResourceLedger` cùng pool ở G3 (ADR 0015 mục 1.6 bước 5).
4. **Cửa sổ đứng yên.** Theo kế hoạch, byte chờ trả của kho chỉ được trả ở lần vẽ sau. Hẹn bảo trì nội bộ của Q-P16
   (WP-LAYER-POOL, cho pool) có áp cho kho này không?

## 7. Lưu ý cho f4

`Gpu::texture_budget` (`gpu/context.rs:734`) tính ngân sách của kho texture bằng ngân sách tổng trừ `fixed_bytes` và byte
pool. f4 phải trừ thêm byte của kho lưới, nếu không việc tạo texture có thể làm tổng vượt trần cứng. Kế hoạch WP-PATH-PERF2
không nhắc hàm này.
