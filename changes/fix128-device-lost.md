# fix128: `OffscreenRenderer::render` trả `Error::Device` sau khi mất device (issue #128)

Trước đây `render` không kiểm mất device (RELEASE_NOTES E4.4; `changes/E-D3.md` mục "Chưa kiểm"): sau
`device.destroy()` thật, một lần `render` hợp lệ PANIC trong wgpu (`create_buffer_init` của buffer instance ở
`encode_layer`, sau bộ chọn), kể cả khi cờ `retained_target` tắt. Nay `render` kiểm ở đầu mỗi lần thử, trước mọi
việc chạm device, và trả `Error::Device("thiết bị GPU đã mất: <lý do của wgpu>")` ở lần đó và mọi lần sau.

## 1. Cơ chế phát hiện (đã đọc mã wgpu 31.0.1, `Cargo.lock`)

Đọc trong `~/.cargo/registry/src/*/`:

- `wgpu-31.0.1/src/api/device.rs`: `Device::destroy` (bỏ map các buffer rồi `inner.destroy()`),
  `Device::set_device_lost_callback`. API công khai của `wgpu::Device` không có hàm hỏi "device còn hợp lệ".
- `wgpu-core-31.0.1/src/device/resource.rs`:
  - `Device::destroy`: chỉ `valid.store(false, Release)`; callback mất device KHÔNG chạy ngay.
  - `Device::maintain`: khi `!device_valid && queue_empty`, lấy `device_lost_closure` và gọi với
    `DeviceLostReason::Destroyed`, thông điệp rỗng; `maintain` chạy ở `Device::poll` và sau mỗi `Queue::submit`
    (`wgpu-core-31.0.1/src/device/queue.rs`, `self.device.maintain(wgt::PollType::Poll, ..)`).
  - `Device::lose` (mất device do driver/HAL, gọi từ `handle_hal_error` và khi submit lỗi): đặt `valid = false`
    rồi gọi closure NGAY, đồng bộ.
  - `Device::is_valid` là `AtomicBool` đọc `Acquire`, chỉ với tới qua `wgpu::Device::as_core()` (clone `Arc`,
    chỉ có trên backend wgpu-core): không dùng.
- `wgpu-core-31.0.1/src/error.rs`: `ErrorType::DeviceLost => return, // will be surfaced via callback`: lệnh trên
  device đã mất KHÔNG báo lỗi qua error scope hay handler, chỉ trả tài nguyên hỏng.
- `wgpu-31.0.1/src/util/device.rs`, `DeviceExt::create_buffer_init`: buffer `mapped_at_creation` rồi
  `get_mapped_range_mut(..).expect("Failed to get mapped range for buffer created with mapped_at_creation")`:
  trên device đã mất buffer hỏng nên `expect` panic (đúng panic của #128).

Chọn: cờ do callback `set_device_lost_callback` đặt (đã gắn sẵn ở `Gpu::new` cho offscreen và `attach_health` cho
cửa sổ). `GpuHealth` thêm `AtomicBool` `is_lost`: `record_lost` ghi lý do (Mutex) rồi `store(true, Release)`;
`is_lost()` là một lần `load(Acquire)`; `lost_message()` trả `None` ngay khi cờ tắt (không khoá, không cấp phát),
chỉ khoá Mutex và chép chuỗi khi đã mất. Không dùng `device.poll` mỗi khung (không rẻ) hay error scope (lỗi
`DeviceLost` bị wgpu nuốt).

## 2. Thay đổi

- `resource/mod.rs`: `GpuHealth::is_lost` (cờ nguyên tử), `lost_message` đọc cờ trước.
- `gpu/textures.rs`: `TextureStore::device_lost` đọc cờ; thêm `lost_message`.
- `gpu/context.rs`: `Gpu::check_device() -> Result<(), Error>`: `Error::Device("thiết bị GPU đã mất: …")`.
- `offscreen.rs`: `render_attempt` gọi `check_device` ngay sau `publish_textures` (thuần CPU: công bố
  `TextureFailure::DeviceLost` và báo sổ texture), TRƯỚC `begin_attempt` (có thể tạo query set/buffer của timer),
  error scope, đích, buffer. Mất device ⇒ `lost_attempt`: chỉ việc CPU như mọi lần thử trả sớm (`scene_events`
  thả `R` và trả sổ, `finish_scene`), `FrameWork::default()` cùng trạng thái/byte của `R`. Headless dùng chung
  `render_attempt`.
- Đường cửa sổ: `Surface::render` (`gpu/surface.rs`) đã kiểm `health.lost_message()` trước error scope và
  `prepare_and_draw`, trả `FrameOutcome::GpuError(Error::Device(..))`, và `surface_stalled` dừng vòng tự vẽ. Không
  sửa (không nhân đôi): nó dùng cùng `GpuHealth`, nay rẻ hơn (một lần đọc nguyên tử khi device còn). Cửa sổ không
  có `R`.
- Chi phí mỗi khung khi device còn: một lần đọc nguyên tử, không cấp phát. Ảnh không đổi (nhánh chỉ chạy khi đã
  mất device), golden không đổi.
- Không thêm mục `pub` nào (`Error::Device(String)` có sẵn). `///` của `render` và `Error::Device`, `docs/SDK.md`
  (mục 5 offscreen, mục `R`, mục 8 Lỗi) và `docs/RELEASE_NOTES.md` (Thay đổi hành vi) cập nhật.

## 3. Test (`src/offscreen/retained_tests.rs`, test đơn vị của crate)

Test GPU tích hợp không gọi được `device.destroy()` (kiểu `wgpu` không lộ ra ngoài crate), nên test nằm trong test
đơn vị có sẵn, chạy trong `cargo test --workspace` (không thêm tệp, không sửa `GPU_TESTS`).

- `destroyed_device_render_returns_device_error` (thay `retained_destroyed_device_never_reallocates`): mẫu device
  thật của E-D3a (`device.destroy()` + `poll`), BỎ `catch_unwind`. Ở `Msaa::Off` và `Msaa::X4` (nếu adapter có),
  mỗi mức với cờ `R` bật và tắt: lần `render` hợp lệ thứ nhất VÀ thứ hai đều `Err(Error::Device(m))`, `m` chứa
  "thiết bị GPU đã mất"; nhật ký bộ chọn rỗng (không vẽ gì); `Failed`, `frame_attempt_id` tăng một, không
  present; `R` Vắng, 0 byte, sổ 0 (cờ tắt: cache `R` chưa đăng ký), `scene_targets_created` không tăng. Panic là đỏ.
- `retained_device_lost_drops_the_target` (mất device giả lập qua `GpuHealth`): 3 lần `render` sau mất device đều
  `Error::Device`, `Failed`, `R` Vắng, sổ 0 (trước: vẽ thẳng `Disabled`, `Ok`).
- `retained_early_return_handles_frame_events`: mất device + thiếu ngân sách CPU nay trả `Error::Device` (mất
  device thắng), vẫn đúng một lần [thả texture, trả byte]; 2 lần sau đều `Error::Device`.
- `device_lost_and_early_return_mutations_are_caught_on_the_gpu`: đột biến mới `NoDeviceCheck` (bỏ kiểm ở
  `render_attempt`) phải làm đỏ `device_lost_scenario` và `early_return_scenario` (lỗi nêu "phải Error::Device");
  giữ `NoEventsBeforeEarlyReturn`. Bỏ `ReallocateAfterDeviceLost` (ba ca GPU) và `PanicBeforeSelect` (cùng móc
  panic giả ở `Gpu::choose_path`): sau mất device `render` trả lỗi trước bộ chọn, nên hai đột biến này không còn
  với tới qua `render`; chốt "device mất" của máy trạng thái vẫn có test CPU (`gpu/retained/tests.rs`,
  `table_device_lost_never_reallocates`, mô hình 3.000 chuỗi, đột biến `ReallocateAfterDeviceLost`).
- `resource::tests::health_records_loss_once_and_counts_uncaptured`: thêm kiểm cờ `is_lost`.

## 4. Đột biến tay (device huỷ thật)

Bản sao worktree (không commit), sửa đúng một dòng ở `render_attempt`:
`if check && let Err(e) = self.gpu.check_device()` ⇒ `if false && check && let Err(e) = self.gpu.check_device()`.
Trên home1 (llvmpipe), `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- destroyed_device
device_lost_scenario retained_device_lost early_return --nocapture`: `test result: FAILED. 2 passed; 3 failed`.

- `destroyed_device_render_returns_device_error` ĐỎ: panic tại
  `wgpu-31.0.1/src/util/device.rs:72:18` (đúng panic của #128).
- `retained_device_lost_drops_the_target` ĐỎ: "khung 0 sau mất device: phải Error::Device(…), được Ok(())".
- `retained_early_return_handles_frame_events` ĐỎ: "phải Error::Device(…), được Err(Budget(…))".

## 5. Lệnh thật (home1, `remote-check.sh`)

- Gate: `cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings &&
  RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked && cargo test --workspace --locked --
  --skip offscreen_ | grep … && python3 tools/check_boundaries.py`: mọi `test result: ok` (lib: 1219 passed,
  0 failed, 13 ignored), không `FAILED`/`panicked`, "Ranh giới kiến trúc: OK".
- Xanh, GPU bắt buộc: `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- device_lost destroyed_device
  early_return health_records --nocapture`: `10 passed; 0 failed`, không `SKIPPED` (cả bốn cấu hình device thật
  chạy). Đột biến tự động trong `device_lost_and_early_return_mutations_are_caught_on_the_gpu` bị bắt:
  `NoDeviceCheck` ở `device_lost_scenario` ("được Ok(())") và `early_return_scenario` ("được Err(Budget(…))");
  `NoEventsBeforeEarlyReturn` ở nhánh mất device ("phải đúng một lần [thả texture, trả byte]: []").
- Cục bộ: `cargo fmt --all -- --check`, `python tools/check_boundaries.py`, `python tools/generate_codemap.py
  --check`, `python tools/check_user_docs.py`: OK. `python -m unittest discover -s tools -p "test_*.py"`: 1 lỗi
  `test_cli_help_says_check_compares_files_on_disk` do console Windows cp1252 không in được chữ có dấu; qua với
  `PYTHONIOENCODING=utf-8`; nhánh không sửa `tools/`.

## 6. Chưa kiểm

- `device.destroy()` rồi `render` NGAY, không `poll`/`submit` nào ở giữa: wgpu-core chưa gọi callback (chỉ gọi ở
  `maintain`), nên cờ chưa bật và `render` vẫn có thể panic như #128. Ngoài crate không gọi được `destroy` (kiểu
  `wgpu` không lộ), engine không tự gọi; mất device do driver đi qua `Device::lose`, gọi callback đồng bộ. Không
  có test cho khoảng hở này.
- Device mất GIỮA một lần `render` (sau khi kiểm): không đổi so với trước (wgpu có thể panic ở `create_buffer_init`);
  không có test.
- Thông báo `Error::Device` của texture (`create_texture`, …) vẫn là "GPU device lost: …" (tiếng Anh, không đổi).
- Đường cửa sổ: chỉ đọc mã (không có test cửa sổ mới). `begin_attempt` của cửa sổ (gọi trước `Surface::render`)
  vẫn có thể tạo timer GPU trên device đã mất ở `ProfileLevel::GpuTimings` (lỗi `DeviceLost` bị wgpu nuốt, không
  panic theo mã đã đọc; chưa chạy).
- `Msaa::Auto` không có trong test device thật.
- Test GPU tích hợp `offscreen_*` (golden) không chạy trong gate này (`--skip offscreen_`). Golden không đổi theo
  lập luận mã (nhánh mới chỉ chạy khi device đã mất), chưa xác nhận bằng chạy.

## 7. Sửa sau review Codex fix128-r1 (0 chặn, 3 nên sửa, 2 nhỏ; đều kiểm lại bằng mã trước khi sửa)

1. `docs/RELEASE_NOTES.md` E4.4 (mục "Đã có" của alpha.1) mâu thuẫn với mục "Thay đổi hành vi" mới. Câu của
   alpha.1 giữ nguyên (đúng với tag `218c7fc`), thêm "Từ sau alpha.1: `OffscreenRenderer::render` trả `Error::Device`
   khi mất device đã được ghi nhận trước lần gọi".
2. Hợp đồng công khai hứa hơn mã: `check_device` chỉ đọc cờ do callback mất device ĐÃ ghi. Giới hạn lại ở `///` của
   `render`, comment ở `render_attempt`, `docs/SDK.md` (mục 5 offscreen, mục 8 Lỗi) và `docs/RELEASE_NOTES.md`: bảo
   đảm khi mất device đã được ghi nhận (callback đã chạy) trước lần kiểm đầu lần thử; CHƯA bảo đảm khi callback chưa
   chạy lúc kiểm hay device mất giữa lần vẽ (hai khoảng hở ở mục 6), khi đó lần `render` ấy vẫn có thể panic.
3. Ca `GpuTimings` trên device huỷ thật (`destroyed_device_render_creates_no_gpu_timer`): `Gpu::begin_attempt` gọi
   `FrameTimer::new` ở lần thử đầu có `GpuTimings`. Hai cách: bộ vẽ `Counters` vẽ một lần, huỷ device, RỒI bật
   `GpuTimings`; và bộ vẽ dựng ở `GpuTimings`, huỷ trước lần vẽ đầu. Mỗi cách hai lần `render` đều `Error::Device`,
   không panic, `Failed`. Quan sát trực tiếp: bộ đếm `cfg(test)` mới `Gpu::frame_timer_inits` đếm số lần GỌI
   `FrameTimer::new` (cả khi adapter không có `TIMESTAMP_QUERY`, nên không phụ thuộc năng lực timestamp), phải vẫn 0;
   thêm `frame_timer_pairs()` là `None`. Đột biến mới `DeviceCheckAfterBeginAttempt` (kiểm mất device SAU
   `begin_attempt`) trong `device_lost_and_early_return_mutations_are_caught_on_the_gpu`, chạy trên device huỷ thật.
4. (nhỏ) `device_error` dùng `starts_with("thiết bị GPU đã mất")` như hợp đồng ở `docs/SDK.md`.
5. (nhỏ) Huỷ device thật gom vào `destroy_device`: kết quả `device.poll(..)` (Ok/Err nguyên văn) nằm trong thông báo
   khi callback chưa ghi nhận mất device, thay cho `let _ =`.

Lệnh thật (home1, `remote-check.sh`, lượt `eng-fix128-f1`): `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib
--locked -- destroyed_device device_lost early_return health_records --nocapture --test-threads=1`: `11 passed;
0 failed`, không `SKIPPED`, `REMOTE_EXIT=0`. Đột biến mới bị bắt: "DeviceCheckAfterBeginAttempt: Counters, GpuTimings
bật sau destroy: lần render 1 sau destroy: render tạo timer GPU trên device đã mất (frame_timer_inits 1)" (không
panic); ba đột biến cũ vẫn bị bắt như mục 5.

Chưa kiểm: dưới đột biến, ca "dựng ở `GpuTimings`" không chạy (kịch bản dừng ở ca đầu đã đỏ); adapter của home1 có
`TIMESTAMP_QUERY` hay không không được ghi (bộ đếm không phụ thuộc điều này). Đường cửa sổ ở `GpuTimings` vẫn như mục 6.

Gate (home1, lượt `eng-fix128-f1gate`, cây của `e0c6fe8`): `cargo fmt --check && cargo clippy --workspace --all-targets
--locked -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked && cargo test --workspace
--locked -- --skip offscreen_ | grep … && python3 tools/check_boundaries.py`: 37/37 `test result: ok` (lib: 1220
passed, 0 failed, 13 ignored), không `FAILED`/`panicked`/`error`, "Ranh giới kiến trúc: OK", `REMOTE_EXIT=0`.
Cục bộ: `cargo fmt --all -- --check`, `python tools/generate_codemap.py --check`, `python tools/check_user_docs.py`,
`python tools/check_boundaries.py`: OK.
