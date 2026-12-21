# RECT-LOCAL-131: độ phủ màu đặc tính từ tâm pixel (issue #131)

Chủ dự án duyệt 2026-12-20. Nhánh `fix/rect-local-from-position`, gốc `7337bb2`
(`origin/main` lúc tạo nhánh; `origin/main` sau đó, `2518887`, chỉ đổi tài liệu, không đổi `crates/`, `tools/`,
`Cargo.lock`).

## 1. Bối cảnh

`paint_rect.wgsl` (CI #130, `changes/WP-GRAD.md` mục 14) và `shadow.wgsl` đã bỏ varying nội suy: rasterizer D3D (WARP)
snap đỉnh về lưới 1/256 px (fixed point 16.8), nên một varying nội suy giữa các đỉnh lệch tới 1/512 px mỗi trục so với
tâm pixel thật. `rect.wgsl` (đường màu đặc) vẫn lấy toạ độ so với tâm hình từ varying `local`. Lệch đó đổi độ phủ SDF tới
≈ 0,0028; ở đoạn tuyến tính của sRGB (giá trị tuyến tính ≤ 0,0031, mép gần trong suốt trên nền tối) một đơn vị độ phủ
đáng ≈ 3.300 mã 8 bit, nên đổi vài mã. Trên llvmpipe `local` cũng lệch tâm pixel, cỡ `1e-4` px, và khác nhau giữa đường
raster 1 mẫu và 4 mẫu (`changes/WP-MSAA.md` mục 10).

## 2. Thay đổi

- `src/gpu/rect.wgsl`: `fs_main` tính `local = in.position.xy - (in.rect.xy + half_size)` (cùng phép và thứ tự với
  `fs_paint` và tham chiếu CPU `px - (x + w · 0,5)`) rồi `rounded_box_distance(local, ...)`. Bỏ varying `local` của
  `VsOut` (`@location(0)`) và lệnh ghi `out.local` của `vs_main`; mọi `@location` còn lại là `flat`. Phần khác của
  shader (nới 1 px, công thức độ phủ, trộn viền, đầu ra premultiplied), instance, layout, pipeline không đổi. Giả định
  như `fs_paint` (ghi ở comment): `position.xy` cùng hệ toạ độ với `rect` (pass không `set_viewport`) và là tâm pixel
  (không sample shading; ở MSAA fragment chạy một lần mỗi pixel, tại tâm).
- `src/gpu/pipeline.rs`: test văn bản `rect_fragment_reads_no_interpolated_varying` (không cần adapter): `VsOut` chỉ có
  trường `flat`, `fs_main` không đọc `in.local` và tính SDF từ `in.position.xy`.
- `tests/offscreen/paint.rs` (tệp `offscreen`, đã có trong `GPU_TESTS`): ba test GPU mới, xem mục 4.
- `src/offscreen/msaa_tests.rs`: chỉ comment (nguyên nhân lệch một mã của `x4_random_layers_match_off_within_one_texel_code`
  là trước #131; trần một mã giữ nguyên).
- `docs/CODEMAP.*`: sinh lại (thêm một test đơn vị ở `gpu`).

## 3. A/B `rt1_ab`: 82/82 ảnh giống từng byte

Lệnh (home1, llvmpipe LLVM 15.0.7, qua `pm/tools/remote-check.sh`, 2026-12-21), mỗi cây một `CARGO_TARGET_DIR`, chạy
nối tiếp:

```sh
MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen rt1_ab -- --ignored --nocapture --test-threads=1
cd $CARGO_TARGET_DIR/tmp/rt1-ab && sha256sum *
```

Cây A = `git archive 7337bb2` (gốc nhánh), cây B = `git archive` của nhánh (sau `0236ef1`, gồm thay đổi shader). Cả hai:
`test result: ok. 2 passed`, 82 tệp. So sha256 từng tệp: 82 giống, 0 khác (không có ảnh nào cần đối chiếu). Cột sha256
là của cả hai cây (bằng nhau).

| # | tệp | sha256 (A = B) | kết quả |
|---|-----|----------------|---------|
| 1 | `flood_first.err` | `656aac33a72d5d0873dacce3a1f2bfa61b2ba31b744627da55fd772f7f883fcc` | giống |
| 2 | `flood_then_profile.160x60.rgba` | `d9cd570966d9df2bcb7874b2985e3eaf58e0634a89f98ec3b7ddadff824bb28d` | giống |
| 3 | `mixed_1_25x.200x75.rgba` | `4982ba3227154ae9a37f24fdee2c49af68c6f0fbc9c1e4ef3c0a88381c986b55` | giống |
| 4 | `mixed_1_5x.240x90.rgba` | `dad50e4535437729919e3473cb066b4345ad91bc863a2a31a546f32851247030` | giống |
| 5 | `mixed_1x.160x60.rgba` | `9a2e6f3cf7a4f6bc37e29173cccb54918954ff7e809173318b9c8bcc7653531a` | giống |
| 6 | `mixed_2x.320x120.rgba` | `b128bee849e0a3cc35f31dc3eb769b6598eb45d3263229f069bd42486507f387` | giống |
| 7 | `paint_1_25x.250x94.rgba` | `a6464a63b15665454591aaa00ef723d1915f3ec79855773b8ad2f76e4d3063eb` | giống |
| 8 | `paint_1_5x.300x113.rgba` | `25cabb75a015b13e2b532d7b2a51322b7a03ad6dd87a85ee0d99fdbaf1e937c5` | giống |
| 9 | `paint_1x.200x75.rgba` | `0365d64415af7d00245c144b3ee0be60b8be1bf6acfabb735c69efd76d7538e3` | giống |
| 10 | `paint_2x.400x150.rgba` | `016bf548a4f13b761452bc788f184ebf04cc4a2896bbd16990337462b8159763` | giống |
| 11 | `profile_1_25x.200x75.rgba` | `8325366ea7af0789aaf2bb17a1285dc69e97565f8f50baea2c93008cd1f194d9` | giống |
| 12 | `profile_1_5x.240x90.rgba` | `b73e529478c01e894beb4f7493ce6f90c1909d063c57759f388367bfb11bc941` | giống |
| 13 | `profile_1x.160x60.rgba` | `d9cd570966d9df2bcb7874b2985e3eaf58e0634a89f98ec3b7ddadff824bb28d` | giống |
| 14 | `profile_2x.320x120.rgba` | `3c0d346eb7fccbc4f9fc5cb9e4abd370b4417d65799ea92245639dbdec1f8630` | giống |
| 15 | `retained_m0_1_5x_again.480x120.rgba` | `83f0fc73e477994d4ff13036ac9e10b31f970d1f8e9458c6c7ded4a7b705735a` | giống |
| 16 | `retained_m0_1_5x_first.480x120.rgba` | `83f0fc73e477994d4ff13036ac9e10b31f970d1f8e9458c6c7ded4a7b705735a` | giống |
| 17 | `retained_m0_1x_again.320x80.rgba` | `d755b48c828624582938016e72d982def928d4a4eb0b98905766714bb1296c32` | giống |
| 18 | `retained_m0_1x_first.320x80.rgba` | `d755b48c828624582938016e72d982def928d4a4eb0b98905766714bb1296c32` | giống |
| 19 | `retained_m20_1_5x_again.480x120.rgba` | `8ef1684014c202f040f86163dcfbb7c6342431bdf364daad9a7b634e869a9604` | giống |
| 20 | `retained_m20_1_5x_first.480x120.rgba` | `8ef1684014c202f040f86163dcfbb7c6342431bdf364daad9a7b634e869a9604` | giống |
| 21 | `retained_m20_1x_again.320x80.rgba` | `63332eb529c4bfe69d334178ffc4a14c95f10a3d297dc82ab132539acd5a5e6c` | giống |
| 22 | `retained_m20_1x_first.320x80.rgba` | `63332eb529c4bfe69d334178ffc4a14c95f10a3d297dc82ab132539acd5a5e6c` | giống |
| 23 | `retained_m2_1_5x_again.480x120.rgba` | `3f6a924d2e8d2d1b341ece52f93d82f697ef564614ce498f48eb8166384b4603` | giống |
| 24 | `retained_m2_1_5x_first.480x120.rgba` | `3f6a924d2e8d2d1b341ece52f93d82f697ef564614ce498f48eb8166384b4603` | giống |
| 25 | `retained_m2_1x_again.320x80.rgba` | `cc745c594df70b0406adec5debbb33794871af09fce2b4f74a99ce1aaa3e169e` | giống |
| 26 | `retained_m2_1x_first.320x80.rgba` | `cc745c594df70b0406adec5debbb33794871af09fce2b4f74a99ce1aaa3e169e` | giống |
| 27 | `retained_mixed_1x.160x60.rgba` | `9a2e6f3cf7a4f6bc37e29173cccb54918954ff7e809173318b9c8bcc7653531a` | giống |
| 28 | `shapes_1_25x.200x75.rgba` | `2986f1aafe62989bcc789674e991308fb647b690aaaad554f9a1d6c6ab74d24d` | giống |
| 29 | `shapes_1_5x.240x90.rgba` | `13631e4863d0ef16c687710b965e54c24321984433d4bc5e9b0ea160e67c4a3c` | giống |
| 30 | `shapes_1x.160x60.rgba` | `a7215aab9df2db418a803fea31578583ea169fb3ebb15e6334ff610a9638f7e4` | giống |
| 31 | `shapes_2x.320x120.rgba` | `a17784bbf7d0bff7fad161a8890393ba8fc6d53e5a8e38bb1285da15fa711dc0` | giống |
| 32 | `short_pool_quota_f01.120x40.rgba` | `20a58262a9e69ad2ca22c20c466a86caaa958793c691231e19cdcade839b1f9b` | giống |
| 33 | `short_pool_quota_f02.120x40.rgba` | `5c959899aa56212f312e7f30eea3ba8fd39797ec31c9a86f90add904906a14e3` | giống |
| 34 | `short_pool_quota_f03.120x40.rgba` | `9f413724164c6306a99871d80a54e51c4210bac029e90eba178b4d8dd4a25251` | giống |
| 35 | `short_pool_quota_f04.120x40.rgba` | `27c7938262016a08df236f7af60f7c54f3d4f2e922361f08989c4c6e54a54195` | giống |
| 36 | `short_pool_quota_f05.120x40.rgba` | `c0f5319707cfe2f89ba4299d616209ad7993982af3de7e9c5a994c60f8c91ca0` | giống |
| 37 | `short_pool_quota_f06.120x40.rgba` | `fe84bd0a84ad183438dd97f31fde80acc0e671e1fd5778d45f57bc43dbb11df8` | giống |
| 38 | `short_pool_quota_f07.120x40.rgba` | `a58311fc40939a51d9c02a6879b3083eaf6dbf1f9ec064ea069de17e4731748f` | giống |
| 39 | `short_pool_quota_f08.120x40.rgba` | `1415353869c15e9f5f46cf2b2b53b2144c8909608e8c5eee76dac13726e52e8d` | giống |
| 40 | `short_pool_quota_f09.120x40.rgba` | `81564a37bffa5752c71c288dd988a9ec02d0d4b49be23a1c82e242b1443bc615` | giống |
| 41 | `short_pool_quota_f10.120x40.rgba` | `cdd1dfb7743ec23e3fc82b6472b9ceaf206ce6b5baa585f53723258d84d9098d` | giống |
| 42 | `short_pool_quota_f11.120x40.rgba` | `8b2935f2ad6742022af0639a3c02f35aa5821b10e3913fd903c8a145cfbce650` | giống |
| 43 | `short_pool_quota_f12.120x40.rgba` | `ff59799e49b675050e9de952d7e38c59a7ff8178feab8e413142778ab1a6b4e5` | giống |
| 44 | `short_pool_quota_f13.120x40.rgba` | `162786c3c4eba22e244e0708578f980d3b677ab91822e45777e37ba2ead246be` | giống |
| 45 | `short_pool_quota_f14.120x40.rgba` | `86d60cd5fb05f27bfcbd35a45ed94afd741b1b6772bbf2aaa8a951cdf7777ba4` | giống |
| 46 | `short_pool_quota_f15.120x40.rgba` | `6d69d27f89c7c0fe5ec7796aa7c8e996a74e07a7e12df0f292bd675b33d8b808` | giống |
| 47 | `short_pool_quota_f16.120x40.rgba` | `b18b11491ef005016863c5033c62679e0f6521fc88b64a5490b2e899ed7e176e` | giống |
| 48 | `short_pool_quota_f17.120x40.rgba` | `5c959899aa56212f312e7f30eea3ba8fd39797ec31c9a86f90add904906a14e3` | giống |
| 49 | `short_pool_quota_f18.120x40.rgba` | `fd00eef842de20ad06c0a2d9bb637e78a1dbc2797ad717ed09f257fcb2ea0d46` | giống |
| 50 | `short_pool_quota_f19.120x40.rgba` | `efd838d7036ffd2697241eebb60d0c48e64ebf1bec21dad868eddf66afe78b2e` | giống |
| 51 | `short_pool_quota_f20.120x40.rgba` | `4aa5926581ae062b039176e9ab976f03c33c56acf2868972fc7e04e4d13aba96` | giống |
| 52 | `short_pool_quota_f21.120x40.rgba` | `fe84bd0a84ad183438dd97f31fde80acc0e671e1fd5778d45f57bc43dbb11df8` | giống |
| 53 | `short_pool_quota_f22.120x40.rgba` | `b85bd2a8bed5d9667103fa7672bfcce312343fa348b17b79a6ecd7e74de868dc` | giống |
| 54 | `short_pool_quota_f23.120x40.rgba` | `bc68762fc4ededd28c1219323bf1f948900d9df3a1f9bc987d59e4214b80a3e5` | giống |
| 55 | `short_pool_quota_f24.120x40.rgba` | `bd2d18b288a3c900446aa89e87ef847328a3eab9b101a985320ee758cca61d18` | giống |
| 56 | `text_1_25x.250x113.rgba` | `5bb0abe3c18a8860552011ca2f02d6f8f627782dc85e360f126359817b6e4273` | giống |
| 57 | `text_1_5x.300x135.rgba` | `771f746b0ab31c5c4b35481a958b196c02881e717be63c81dbc0099cc117c527` | giống |
| 58 | `text_1x.200x90.rgba` | `8ecd85d2fa1232a86efe3c63f25ccecfbf153ce04decc936f9af4517c46a0009` | giống |
| 59 | `text_2x.400x180.rgba` | `6b176a3ce1fcec7e8a89fa3797e8ca563c92d24bc884321fa1c66a50ae9cc117` | giống |
| 60 | `viewport_1_25x.200x75.rgba` | `b7aeaaebf10444c49810637cbbc290c8120327b076950568cc33e9012ef18f61` | giống |
| 61 | `viewport_1_5x.240x90.rgba` | `f394e31197c16d96436abb497034b272697e05b49261143bebc675659de53957` | giống |
| 62 | `viewport_1x.160x60.rgba` | `c0c2f7ca6c38dd3b811dbed24322c4a8e300ed35b992868f9bc7259534bb8b2c` | giống |
| 63 | `viewport_2x.320x120.rgba` | `8c202a92759713f91899644f176efab428eddc10c810adab8aaf4275a8ae4962` | giống |
| 64 | `viewport_transparent_1_25x.200x75.rgba` | `b50bacf67fba148fca324ea2dce48039c33c16163a6ddf96531fa2707e8761eb` | giống |
| 65 | `viewport_transparent_1_5x.240x90.rgba` | `fcfe34711437ad02f1a4f3c8c272343ccef33f8049bdf78ded6b495164705318` | giống |
| 66 | `viewport_transparent_1x.160x60.rgba` | `cb518f2461d2004eb870dafabc69b96a952670c6bc8dda942b350e9f8b39b906` | giống |
| 67 | `viewport_transparent_2x.320x120.rgba` | `a84c18fea7c8d0fce2c671f3e9e8202e6893c6f82d64cfa47c56711ada892df3` | giống |
| 68 | `viewports_m0_1_5x.480x120.rgba` | `83f0fc73e477994d4ff13036ac9e10b31f970d1f8e9458c6c7ded4a7b705735a` | giống |
| 69 | `viewports_m0_1x.320x80.rgba` | `d755b48c828624582938016e72d982def928d4a4eb0b98905766714bb1296c32` | giống |
| 70 | `viewports_m0_2x.640x160.rgba` | `022d9957ffe82d776237dd538c489103037306983574203a4dfec0dc911ee58c` | giống |
| 71 | `viewports_m15_1_5x.480x120.rgba` | `9c8e79d4a1fd4620f8060cf53c3f7626fdf772fdb09ddeac6fbb6a22c53ff315` | giống |
| 72 | `viewports_m15_1x.320x80.rgba` | `5b5f614e4ca039c1c4ad8562a2bbf930f23f1c15a4f4151a7e20c058967918ec` | giống |
| 73 | `viewports_m15_2x.640x160.rgba` | `54aae77bf1c2c9c20b427ec9ed6bc5ddecba2313a2d1fb0675da6a3fb34c782b` | giống |
| 74 | `viewports_m16_1_5x.480x120.rgba` | `18168626f05d7ecbfe86aabc7267cbf59f90ef6384c9fdab34b4d19cc924366e` | giống |
| 75 | `viewports_m16_1x.320x80.rgba` | `52b1abb8102155fa939c6231e19d0446d7143446aa3b3dae9599924ddb16919f` | giống |
| 76 | `viewports_m16_2x.640x160.rgba` | `0563579604e3ac3c8d8871c4978c10daf6defa0abcf418238acbcef49279901e` | giống |
| 77 | `viewports_m1_1_5x.480x120.rgba` | `d9ce67ca1fb92c1e7e31eac569c53065dddf5ea85876480f756ab79245c73101` | giống |
| 78 | `viewports_m1_1x.320x80.rgba` | `53b9176e938de6ec034e8d5cf6b1cf544368df504d0c749f5ecd7b199ce125a2` | giống |
| 79 | `viewports_m1_2x.640x160.rgba` | `1474c3bd8620f27b27ee6c40c5245cd25456db38d501617729d7e32ecb4a2f24` | giống |
| 80 | `viewports_m20_1_5x.480x120.rgba` | `8ef1684014c202f040f86163dcfbb7c6342431bdf364daad9a7b634e869a9604` | giống |
| 81 | `viewports_m20_1x.320x80.rgba` | `63332eb529c4bfe69d334178ffc4a14c95f10a3d297dc82ab132539acd5a5e6c` | giống |
| 82 | `viewports_m20_2x.640x160.rgba` | `5d8a8ff76112ea60cfc022ddcd29bf75103f3d9e766d563791da8e4d0e17e130` | giống |

## 4. Test mới và đột biến

Ba test GPU mới trong `tests/offscreen/paint.rs` (module của `tests/offscreen.rs`, `offscreen` đã có trong `GPU_TESTS`;
không thêm tệp test GPU), adapter phần mềm, `Msaa::Off` và `Msaa::X4`, nền đen đục, có bo góc, viền, hình mảnh, bán
kính bị kẹp:

| test | kiểm | scale |
|------|------|-------|
| `fractional_solid_rects_cover_from_the_pixel_centre` | toạ độ dyadic (bội 1/1024 px): ≤ 3/255 so với tham chiếu CPU tại tâm pixel; 3 bản dời nguyên pixel giống từng byte; `X4` = `Off` từng byte | 1, 2 |
| `fractional_solid_rects_cover_alike_far_from_the_origin` | cùng cảnh vẽ ở `x = 0` và dời 3.072 px trong một ảnh: hai khối giống từng byte (độ phủ không phụ thuộc toạ độ tuyệt đối của đỉnh) | 1, 2 |
| `fractional_solid_rects_draw_the_same_at_off_and_x4` | toạ độ không dyadic, mép đặt độ phủ 0,0005–0,0029 (mã 2–10): ≤ 3/255 so với tham chiếu CPU; `X4` = `Off` từng byte | 1; 1,5 |

Mỗi test khẳng định cảnh có ≥ 100 (hai test đầu) hoặc ≥ 1.000 pixel ở đoạn tuyến tính của sRGB (đo: 1.698 và 4.672).
Thêm test văn bản `gpu::pipeline::tests::rect_fragment_reads_no_interpolated_varying` (không cần adapter).

Kết quả trên nhánh (home1, llvmpipe): cả ba qua; lệch lớn nhất so với tham chiếu CPU 1/255, 0 pixel vượt 3; `X4` khác
`Off` 0 pixel; bản dời khác bản gốc 0 pixel.

Ba test vẽ qua `common::MsaaRenderer::render` (helper `software_off_and_x4`, review r1): khung `X4` hạ xuống 1 mẫu
(`effects_degraded` ≠ 0, hay đỉnh target tạm không chứa attachment 4 mẫu) là lỗi, nên `X4` = `Off` không xanh giả vì
khung `X4` thật ra vẽ 1 mẫu. Adapter không vẽ được 4 mẫu (`Error::Unsupported` khi tạo bộ vẽ `X4`) thì test in
`SKIPPED-CAPABILITY` và không so gì. Trên llvmpipe các khẳng định 4 mẫu này qua ở cả lượt đột biến và lượt gate dưới đây.

**Đột biến** (cây nhánh với `rect.wgsl` của `7337bb2`, tức đọc lại varying `in.local`), home1, llvmpipe. Hàng
`rect_fragment_reads_…` đo ở lượt đầu; ba test GPU đo lại ở `ca96f44` (sau review r1) và cho cùng kết quả:

| test | kết quả với đột biến |
|------|----------------------|
| `rect_fragment_reads_no_interpolated_varying` | ĐỎ (`VsOut: 4 biến liên giai đoạn`) |
| `fractional_solid_rects_cover_alike_far_from_the_origin` | ĐỎ: scale 1, `Off`, 127 pixel của khối dời 3.072 px khác khối gốc |
| `fractional_solid_rects_cover_from_the_pixel_centre` | qua (0 pixel lệch ở cả ba khẳng định) |
| `fractional_solid_rects_draw_the_same_at_off_and_x4` | qua (`X4` khác `Off` 0 pixel) |

Nghĩa là trên llvmpipe varying `local` đủ chính xác ở toạ độ nhỏ (≤ 252 px), kể cả giữa đường raster 1 và 4 mẫu ở hai
cảnh này; sai số làm tròn của nội suy chỉ đổi mã khi toạ độ tuyệt đối lớn (≈ 3.000 px, `ulp` 2,4e-4 px). Lệch kiểu D3D
(snap đỉnh 1/256 px, tới 1/512 px) KHÔNG tái hiện được trên llvmpipe; hai test toạ độ nhỏ nhắm vào nó trên adapter D3D
(WARP). Chưa chạy trên D3D/WARP: không khẳng định gì về kết quả ở đó.

Job `check (windows-latest)` của CI chạy `cargo test --workspace --locked` KHÔNG đặt `MACON_REQUIRE_GPU` và không
`--nocapture`: thiếu adapter thì ba test in `SKIPPED:` rồi vẫn qua (`tests/common/mod.rs`, `skip_required`), và log của
test qua không in gì (kể cả dòng `adapter ...` và `MEASURED rect131`). Nên job Windows xanh CHƯA chứng minh ba test đã
chạy trên D3D/WARP. Cách chứng minh được: mục 7 (đề xuất, chờ chủ dự án).

## 5. Gate

home1 (llvmpipe), 2026-12-21, cây nhánh ở `3a27ec3`, một lượt `remote-check.sh`, KHÔNG đặt `MACON_UPDATE_GOLDEN`:

```sh
cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings \
  && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked \
  && cargo test --workspace --locked -- --skip offscreen_ && python3 tools/check_boundaries.py \
  && python3 -m unittest discover -s tools -p "test_*.py" && python3 tools/generate_codemap.py --check
MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --no-fail-fast --lib --test <20 tệp của GPU_TESTS> -- --nocapture
```

- Chuỗi đầu: mọi `test result: ok`, 0 FAILED; `Ranh giới kiến trúc: OK`; unittest `Ran 282 tests ... OK`; CODEMAP khớp.
- Lượt GPU (`--lib` và 20 tệp của `GPU_TESTS`): mã thoát 0, mọi `test result: ok` (lib 1.258 qua, 15 bỏ qua có chủ
  đích), 0 dòng `SKIPPED:`, 0 `HANG:`, 15 dòng `SKIPPED-CAPABILITY` (không xem từng dòng; ở `main` đã có loại này). Dòng `panicked` trong log là của test `should_panic`/bắt lỗi có chủ đích.
- Golden: sha256 của 43 tệp `tests/golden/*` và `tests/golden/cpu/*` trước và sau lượt GPU giống nhau; không test golden
  nào đỏ, nên không ảnh golden GPU nào đổi byte trên llvmpipe.

Lượt lại sau review r1: cây nhánh ở `ca96f44`, cùng hai lệnh trên trong một lượt `remote-check.sh` (thêm
`set -o pipefail`, để `cargo test | grep` không che mã lỗi), KHÔNG đặt `MACON_UPDATE_GOLDEN`: `REMOTE_EXIT=0`. Chuỗi
đầu: mọi `test result: ok`; `Ranh giới kiến trúc: OK`; unittest `Ran 307 tests ... OK`; CODEMAP khớp. Lượt GPU: mã
thoát 0, 21 dòng `test result: ok` (lib 1.258 qua), 0 `SKIPPED:`, 0 `HANG:`, 15 `SKIPPED-CAPABILITY` (14
`msaa-scissor-leak`, 1 "adapter phần mềm, không có VRAM riêng"; không dòng nào của ba test #131). Sau r1 shader chỉ đổi
chú thích (`paint_rect.wgsl`, `shadow.wgsl`), không đổi mã, nên A/B `rt1_ab` (mục 3) không chạy lại; sha256 golden không
so lại ở lượt này.

## 6. Hiệu năng

Chưa đo. Shader đơn giản hơn (một varying `vec2` ít hơn, thêm một phép trừ ở fragment). Đề nghị PM đo ABBA
(`frame_report` hoặc bench màu đặc, nhánh với `7337bb2`) khi home1 yên.

## 7. Rủi ro

- D3D (WARP, Windows): sửa nhắm đúng lệch snap đỉnh 1/256 px của rasterizer D3D, như `paint_rect.wgsl` ở CI #130
  (`changes/WP-GRAD.md` mục 14); chỉ được kiểm gián tiếp (llvmpipe, mô hình). Job Windows của CI xanh không chứng minh
  ba test đã chạy trên WARP (mục 4). **Đề xuất, CHỜ chủ dự án duyệt** (đổi `.github/workflows/ci.yml`; nhánh này không
  đổi tệp đó): (a) đặt `MACON_REQUIRE_GPU: "1"` cho bước `cargo test` của job Windows, để thiếu adapter là lỗi chứ không
  `SKIPPED:` rồi qua; (b) thêm một bước chạy ba test với `--nocapture`, vd.
  `cargo test -p macon-engine --locked --test offscreen fractional_solid_rects -- --nocapture`, để log có tên adapter
  (dòng `adapter (prefer_software=true): ...`) và các dòng `MEASURED rect131`. (a) chỉ chứng minh có adapter; biết đó là
  WARP và xem số đo thì cần (b). Chưa kiểm: (a) có làm đỏ test GPU khác trên Windows hay không.
- Giả định của `fs_main` (như `fs_paint`): `position.xy` cùng hệ toạ độ với `rect` (pass không `set_viewport`, không
  offset) và là tâm pixel (không sample shading). Thêm viewport con, offset của pass hay sample shading thì phải xem lại cả
  ba shader `rect.wgsl`, `paint_rect.wgsl`, `shadow.wgsl`.
- Ảnh có thể đổi trên adapter có nội suy kém chính xác hơn tâm pixel (D3D), ở pixel mép trong đoạn tuyến tính của sRGB;
  theo hướng gần tham chiếu CPU hơn. Golden GPU hiện có không đổi trên llvmpipe (mục 5).

## 8. Cổng GPU Windows (chủ dự án duyệt 2026-12-21, bình luận trên #197)

Quyết định: được đổi `.github/workflows/ci.yml` để Windows có cổng GPU thật tương đương Linux, không bỏ test/golden, không
đổi dung sai, không ép backend Linux. Đề xuất (a)+(b) của mục 7 được thay bằng cổng đầy đủ hơn:

- Job `gpu-linux` thành job `gpu` có ma trận hai chân; tên hiển thị của chân Linux GIỮ NGUYÊN
  (`gpu offscreen tests (ubuntu, lavapipe)`), chân mới là `gpu offscreen tests (windows, WARP)`. Danh sách `GPU_TESTS` vẫn
  một nguồn duy nhất cho cả hai. Mọi chỗ khác (tài liệu cũ, chú thích) nói `gpu-linux` nghĩa là chân Linux của job `gpu`.
- Cả hai chân: `MACON_REQUIRE_GPU=1`, `--nocapture`, bước ví dụ `runtime_headless`, bước `cargo test --lib`, và bước "Không được
  xanh giả" (cấm `SKIPPED:` và `HANG:`, đếm `SKIPPED-CAPABILITY:`, đòi đủ binary, đòi có dòng
  `adapter (prefer_software=true): <adapter phần mềm>`: `llvmpipe` ở Linux, `Microsoft Basic Render Driver` ở Windows), và
  tóm tắt có danh sách dòng `adapter`/`MEASURED`/`SKIPPED-CAPABILITY` trong step summary.
- Chân Windows chỉ khác Linux ở: không cài lavapipe/font (runner Windows có sẵn adapter WARP và font hệ thống); hạn thời gian dài
  hơn (45 phút, biên dịch trên Windows chậm hơn).
- Job `check` (ma trận ubuntu/windows) giữ nguyên.
- README dòng CI sửa một câu cho đúng tên job mới (README vẫn chờ chủ dự án duyệt nội dung).
- Chưa biết trước: chân Windows có làm đỏ test GPU nào chưa từng chạy với `MACON_REQUIRE_GPU=1` trên WARP hay không; nếu
  đỏ, đó là phát hiện thật, báo cáo, không nới cổng.

