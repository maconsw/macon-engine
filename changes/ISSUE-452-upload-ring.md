# ISSUE-452: nạp ảnh lớn mỗi khung không xin bộ nhớ của driver

Mã wgpu đọc ở bản 31.0.1 (`wgpu-core`, `wgpu-hal`, `wgpu`) và `gpu-allocator` 0.28.0.

## Ai tạo bộ đệm tạm mỗi khung

| Nguồn | Cỡ | Tạo ở | Sống tới | Dùng lại |
|---|---|---|---|---|
| Nạp ảnh, `Queue::write_texture` | cả vùng ghi, hàng đệm tới 256 byte (2048²: 16 MiB) | `StagingBuffer::new`, `wgpu-core/src/device/queue.rs:1277`, `:1293` | GPU xong submit chứa nó | không |
| Atlas chữ, `write_texture` mỗi glyph mới | vài trăm byte tới vài KiB | như trên, gọi từ `gpu/text_render.rs:560` | như trên | không; chữ cũ không ghi gì |
| Instance, paint, path | theo cảnh | `create_buffer` với `mapped_at_creation`, `gpu/batch.rs:228`; wgpu thêm một staging cùng cỡ khi buffer không map thẳng được (`wgpu-core/src/resource.rs:258`) | hết khung | không |
| `Queue::write_buffer` | cả dữ liệu | `wgpu-core/src/device/queue.rs:914` | như `write_texture` | không; mã sản phẩm không gọi nó mỗi khung |

`StagingBuffer::new` (`wgpu-core/src/resource.rs:1505`) xin bộ nhớ, `Drop` của `FlushedStagingBuffer` (`:1655`) trả lại. Không có pool.

## Vì sao khối nhỏ làm chậm

- Bộ cấp phát trả một khối chung ngay khi nó rỗng, trừ khối chung cuối cùng của loại bộ nhớ.
- Cỡ khối phía CPU (`wgpu-hal/src/lib.rs:471`): `Performance` 64 đến 128 MiB, `MemoryUsage` 4 đến 32 MiB.
- Bộ đệm 16 MiB không vừa khối 4 MiB đang có, nên mỗi lần nạp xin một khối rồi trả khối đó.
- Số đo RTX (`gpu-blocks446.log`) khớp: `MemoryUsage` có 800 khối 16 MiB trong 800 khung. `Manual` 32 đến 256 trên DirectX 12 có 800 khối 32 MiB, và chậm hơn nữa.

Hai ca log cho thấy còn nguồn khác: nạp ảnh 1440p và 4K, 4 mẫu. Ở đó attachment 4 mẫu cũng được cấp lại mỗi khung, cả ở `Performance` (800 khối 256 MiB). Vòng dưới đây không chữa phần đó.

### 264 đến 272 khối 32 MiB ở Vulkan 4 mẫu, 1440p và 4K

Đó là bộ đệm tạm của chính `write_texture`, trong lúc GPU chậm hơn nhịp nạp.

- Trên Vulkan, wgpu để bộ đệm tạm ở một bể riêng (`wgpu-hal/src/vulkan/memory.rs:65`). Khối host nhỏ nhất của bể này bằng một phần tư bể
  chung (`wgpu-hal/src/lib.rs`, `transient`): với `Performance` là 16 MiB, khối kế là 32 MiB. DirectX 12 không có bể này, khối 64 MiB
  chứa được bốn lần nạp, nên log có 0 khối.
- Vẽ xong trước lần nạp sau (1 mẫu): một khối 32 MiB được xin lúc đầu rồi giữ lại, đúng 4 khối trong 4 vòng.
- 4 mẫu ở 1440p và 4K: GPU còn đọc hai bộ đệm cũ khi lần nạp thứ ba tới. Hai bộ đệm lấp đầy khối 32 MiB, nên lần thứ ba xin khối mới, rồi
  khối cũ rỗng và bị trả. Cứ 3 khung một khối: mô phỏng thuật toán của `gpu-allocator` cho 66 khối trong 200 khung, tức 264 trong 4 vòng, và
  64 MiB bể tạm. Log có 264 đến 272 khối, và đỉnh 448 MiB = 128 + 256 + 64.
- Vòng bỏ được phần này, vì các bộ đệm của nó nằm ở bể chung và không bị trả giữa các khung. Khối 256 MiB trong cùng các ca là của attachment
  4 mẫu, vòng không chữa.

Bộ đo nay in tên chủ của mỗi khối mới (`BLOCKS`). Đo khói ngày 2026-12-25 trên lavapipe (4K, cảnh `thư-viện-ảnh`): mọi khối 32 MiB mới ở
`performance` là `(wgpu internal) Staging`, và `performance-ring` không có khối 32 MiB nào. Tên chủ trên RTX thì chờ lượt đo kế.

## Vòng bộ đệm (`gpu/uploads.rs`)

| Câu hỏi | Trả lời |
|---|---|
| Lần nào đi qua vòng | Ghi texture từ 1 MiB. Nhỏ hơn giữ `write_texture` |
| Thứ tự | Chép và submit ngay. Submit đó mang theo mọi `write_*` trước nó; mọi lệnh sau nằm ở submit sau |
| Khung bị từ chối | Không liên quan: lần nạp đã submit trước khung |
| Dùng lại | `map_async` sau submit; callback ghi một ô nguyên tử. Bộ đệm chưa map lại thì không dùng |
| Trần | `min(64 MiB, ngân sách còn dư)`. Không vừa, hoặc một lần nạp lớn hơn trần, thì đi qua `write_texture` |
| Ngân sách | Vòng nhường chỗ trước mọi tài nguyên khác, nên không lần tạo nào bị từ chối vì nó. Trong một khung, phần khung cấp thêm có thể tạm chồng lên phần vòng đang giữ; cuối khung vòng co lại |
| Sổ | `ResourceStats::upload_buffer_bytes`, ngoài `gpu_bytes_held` vì đây là bộ nhớ CPU ghi được |
| Rảnh | Thả sau 1 giây không có lần nạp lớn. Cửa sổ đứng yên có hẹn thức một lần cho việc này. Headless và offscreen thả ở khung hay sự kiện đầu tiên sau hạn đó, kể cả khi không khung nào theo sau lần nạp |
| Mất device | Thả ngay ở lời gọi đầu tiên thấy nó |
| Web | Không chỗ nào chờ map: callback tới sau một lượt của vòng lặp sự kiện. Thả bộ đệm bằng `destroy()`, vì `drop` ở đó phải chờ JS dọn rác. Chưa chạy trên trình duyệt |

Cái giá: thêm một `queue.submit` cho mỗi lần nạp lớn, ngoài submit duy nhất của khung (S-1), và tối đa 64 MiB trong lúc đang nạp.

### Vì sao không dùng `StagingBelt`

- Nó không có trần byte và không có cách nhường ngân sách.
- Nó chỉ bỏ khối thừa khi gọi `discard_free_chunks`; `finish` và `recall` phải bọc đúng submit của người gọi, nên lệnh chép phải chờ khung. Khi đó một `write_texture` nhỏ gọi sau lại chạy trước.
- Vòng của engine cần đúng một bộ đệm mỗi lần nạp, không cần chia nhỏ.

## Đo khói trên lavapipe (2026-12-25, home1, 12 khung mỗi ca)

| | Không vòng | Có vòng |
|---|---|---|
| Bộ đệm nạp tạo mới, 6 ca | 12 trong 12 khung | 0 trong 12 khung; một ca 1 (1440p, 4 mẫu, `performance-ring`) |
| Ảnh | | giống từng byte ở cả 6 ca |

**Vòng không bỏ hết khối mới.** `usage-ring` còn 6 khối 32 MiB trong 12 khung ở ba ca (1080p 1 và 4 mẫu, 4K 1 mẫu). Các khối này không
phải của bộ đệm nạp, vốn không được tạo thêm. Bộ đo huỷ rồi tạo lại cả texture 2048² mỗi khung, nên nhiều khả năng đó là khối của
texture. Log RTX cũng có dấu hiệu này ở Vulkan 1080p 1 mẫu (100 khối 32 MiB và 96 khối 64 MiB, ngoài 800 khối 16 MiB). Vì vậy `usage-ring`
có thể vẫn trượt ở vài ca. Ứng dụng dùng `update_texture` thay cho huỷ rồi tạo thì không gặp phần này.

## Có ích ở cỡ khối hiện nay không

Về số lần xin khối của driver: gần như không. `Performance` đã có 0 đến 4 khối mới trong ca nạp ảnh 1080p. Vòng chỉ bỏ việc tạo và huỷ một buffer mỗi lần nạp; phép đo RTX (`performance-ring`, ba cảnh) sẽ cho biết có đáng kể không.

## Lưới 3D (cho PR #458)

`create_mesh` tính chỗ dư mà không trừ byte của vòng, nên vòng chỉ nhường ở cuối khung sau. Hiện kho lưới chỉ biên dịch trong test, nên chưa
sửa. PR nào đưa `create_mesh` vào bản phát hành thì gọi `fit_uploads` ngay sau khi tạo lưới, kèm test như
`the_ring_only_uses_the_spare_budget`.

## Đổi cỡ với 4 mẫu (đề xuất, chưa làm)

Attachment 4 mẫu theo đúng cỡ cửa sổ, nên mỗi bước kéo tạo cái mới.

- **Làm tròn cỡ attachment: không được.** WebGPU đòi attachment nhiều mẫu và đích resolve cùng cỡ. Đích resolve là bề mặt, nên muốn làm tròn phải thêm một đích trung gian và một lần chép mỗi khung.
- **Giữ ô cũ vài khung: không giúp.** Ô chỉ dùng lại khi trùng cỡ, mà kéo cửa sổ hiếm khi trùng. Nó còn tốn thêm 4 lần cỡ cửa sổ mỗi ô.
- **Nên thử: vẽ 1 mẫu trong lúc đang kéo, trở lại 4 mẫu khi cỡ đứng yên vài khung.** Bỏ hẳn phần cấp phát và ít bộ nhớ hơn, nhưng cạnh hình răng cưa trong lúc kéo: ảnh đổi, nên cần chủ dự án quyết.
- **Hoặc: khối nhỏ cho RAM, khối lớn cho card.** `MemoryHints` của wgpu 31 không cho đặt riêng hai cỡ (issue gfx-rs/wgpu#8625).

## Kiểm

- Test: `gpu/uploads/tests.rs`. Đột biến: `python3 changes/ISSUE-452-upload-ring/mutate.py` (chạy trên một bản chép của cây; `--part 1/2` và `--part 2/2` chạy cùng lúc được trên hai bản chép).
- Đo trên RTX: [`ISSUE-311-blocks/README.md`](ISSUE-311-blocks/README.md).
