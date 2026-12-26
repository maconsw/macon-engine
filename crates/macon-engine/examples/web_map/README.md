# Ví dụ `web_map`: bản đồ 2D trong trang web

Trang HTML gửi danh sách lô đất (JSON) vào ứng dụng; ứng dụng vẽ bằng Macon Engine trên một `<canvas>`. Kéo để dịch, cuộn hoặc chụm hai ngón để
phóng, bấm một lô thì trang nhận mã của lô. Trang gỡ rồi mở lại bản đồ được, và nạp font cho nhãn tiếng Việt. Phần còn lại của trang là HTML thường. Dữ liệu do trang tự bịa.

Chạy trên web là **Experimental**. Ví dụ đã được biên dịch cho web và phần tính toán đã được kiểm bằng test trên native, nhưng
phần gỡ và mở lại đã chạy trong Edge ẩn (RTX 5060). Chrome, cửa sổ Edge thường và phần font **chưa thử**: danh sách kiểm tay ở dưới còn phải làm.

## Các tệp

| Tệp | Nội dung |
|---|---|
| `map.rs` | Đọc JSON, dịch, phóng, bấm trúng, dựng cảnh và nhãn, hộp thư `Inbox`. Không biết gì về trình duyệt; `tests/web_map.rs` kiểm tệp này |
| `main.rs` | `App` nối `map.rs` với engine, và các hàm cho trang gọi (`startMap`, `stopMap`, `setLots`, `setFont`, `onLotClick`) |
| `index.html` | Trang: nút gửi dữ liệu, gỡ và mở lại bản đồ, tự thử 20 vòng, chỗ hiện lô vừa bấm |

## Dựng và chạy

Cần một lần: `rustup target add wasm32-unknown-unknown`, và `wasm-bindgen-cli` đúng phiên bản `wasm-bindgen` trong `Cargo.lock`
(hiện là `cargo install wasm-bindgen-cli --version 0.2.130 --locked`). Từ gốc repo:

```sh
cargo build -p macon-engine --example web_map --target wasm32-unknown-unknown --release --locked
wasm-bindgen --target web --no-typescript --out-dir target/web_map target/wasm32-unknown-unknown/release/examples/web_map.wasm
cp crates/macon-engine/examples/web_map/index.html target/web_map/
cp crates/macon-engine/tests/fonts/BeVietnamPro-Regular.ttf crates/macon-engine/tests/fonts/OFL.txt target/web_map/
python -m http.server 8080 --bind 127.0.0.1 --directory target/web_map
```

Mở `http://localhost:8080/`. WebGPU cần `https` hoặc `localhost`; mở tệp trực tiếp (`file://`) không chạy.

`OFL.txt` là giấy phép của font Be Vietnam Pro; phát hành tệp font ở đâu thì giấy phép đi cùng ở đó.

Bản cửa sổ, với năm lô dựng sẵn: `cargo run -p macon-engine --example web_map`.

## Trang và ứng dụng nói chuyện thế nào

```js
import init, { startMap, stopMap, setLots, setFont, onLotClick } from "./web_map.js";
await init();                          // một lần cho cả trang
startMap("macon");                     // <canvas id="macon">
onLotClick((id) => console.log(id));   // null khi bấm chỗ trống
setLots(JSON.stringify({ lots: [
  { id: "A-1", x: 0, y: 0, w: 5.5, h: 17, state: "free" },   // mét, y hướng xuống; state: free | held | sold
], labels: [                           // không bắt buộc
  { text: "Bến Suối · Trạm y tế", x: 30, y: 39.5, size: 5 },  // x, y: tâm nhãn; size: cỡ chữ, cũng bằng mét
] }));
```

- **Vào.** `setLots` đọc JSON ngay. Sai thì ném `Error` và bản đồ giữ dữ liệu cũ. Đúng thì để dữ liệu vào `Inbox` rồi gọi
  `Proxy::wake`; ứng dụng nhận `PlatformEvent::Woken` và lấy ra. `Proxy` lấy từ `Context::proxy` ở sự kiện đầu tiên. Gọi được
  nhiều lần, kể cả trước khi GPU sẵn sàng và ngay trong hàm của `onLotClick`; không phải tải lại module.
- **Ra.** Ứng dụng tự tính lô nào nằm dưới con trỏ rồi gọi hàm mà trang đã đưa. Engine không biết gì về lô.
- Gói mới giữ nguyên khung nhìn, và giữ lô đang chọn nếu mã của nó còn. Hai lô cùng mã thì cả gói bị từ chối.
- **Cỡ canvas.** Engine ghi cỡ ban đầu vào `style` của canvas. Muốn canvas theo bố cục của trang thì đặt `width` và `height` kèm
  `!important` như trong `index.html`.
- **Viền và đệm.** Đừng đặt `border` hay `padding` lên chính canvas: toạ độ con trỏ sẽ lệch, bấm và phóng không đúng chỗ. Bọc
  canvas bằng một phần tử ngoài rồi đặt lên phần tử đó, như `#frame` trong `index.html`:

  ```html
  <div style="border: 1px solid #b8b8c0; padding: 8px"><canvas id="macon" style="display: block"></canvas></div>
  ```

Giới hạn: mỗi khung dựng lại toạ độ của mọi lô trên CPU, đủ cho vài nghìn lô. Lô chỉ là hình chữ nhật không xoay. Nhãn không có
viền và không tự tránh nhau: thu nhỏ hết cỡ thì chúng chồng lên nhau.

## Gỡ và mở lại

`stopMap` dừng ứng dụng, gỡ mọi hàm nghe và huỷ thiết bị GPU. Nó trả về ngay; canvas mang `data-macon-state="stopped"` khi xong, và chỉ
từ đó `startMap` mới chạy lại được (gọi sớm thì ném `Error` nói phải đợi `stopped`). Mỗi module wasm chạy một bản đồ tại một thời điểm.

```js
// Kết thúc cả khi canvas `failed`: từ đó nó không bao giờ thành `stopped`.
const stopped = (canvas) => new Promise((done) => {
  const check = () => {
    if (!["stopped", "failed"].includes(canvas.dataset.maconState)) return;
    watch.disconnect();
    done();
  };
  const watch = new MutationObserver(check);
  watch.observe(canvas, { attributes: true, attributeFilter: ["data-macon-state"] });
  check();
});

if (stopMap("macon")) await stopped(canvas);   // false: không có bản đồ nào đang chạy
canvas.remove();
```

- **Giữ tham chiếu tới chính phần tử canvas**, đừng tìm lại theo id sau khi gỡ: lúc đó id có thể đã thuộc canvas mới.
- **React.** Giữ phần tử lấy từ `ref` trong một biến của effect. Hàm dọn dẹp của effect không đợi được, nên cất promise của `stopped(canvas)`
  ra ngoài component và `await` nó trước `startMap` kế tiếp. StrictMode gỡ rồi mở lại ngay khi dựng, nên thiếu bước này là gặp lỗi ở lần
  chạy đầu.
- Mở lại là một ứng dụng mới: gửi lại dữ liệu và font. Dữ liệu gửi lúc bản đồ đang gỡ nằm chờ lần mở sau.
- Gỡ lúc trạng thái còn `starting` thì engine đợi trình duyệt trả lời yêu cầu GPU (nhiều nhất 30 giây) rồi mới `stopped`.
- **Canvas bị bỏ khỏi trang mà không gọi `stopMap`** thì ứng dụng tự dừng sau 5 tới 10 giây. Khi kiểm tay hoặc viết test
  đợi theo giờ thì đợi 12 giây. Muốn gắn lại đúng canvas đó (như `keep-alive` của Vue) thì phải đợi `stopped` rồi gọi
  `startMap` lại. Canvas chỉ bị ẩn (`display: none`) thì vẫn chạy, và ứng dụng thức dậy mỗi 5 giây để
  kiểm xem canvas còn trong trang không; canvas đang hiện thì không có nhịp này.
- Sau một lần panic, `stopMap` trả `false` và module không chạy lại được: phải tải lại trang.
- Bộ nhớ wasm được lần mở sau dùng lại nhưng không bao giờ thu nhỏ. Đạt nghĩa là nó đi ngang sau vài vòng.

## Font và chữ Việt

Trình duyệt không cho đọc font hệ thống: chưa có font thì không có chữ. Trang tự tải tệp rồi đưa byte vào:

```js
const reply = await fetch("./BeVietnamPro-Regular.ttf");
if (!reply.ok) throw new Error(`font: HTTP ${reply.status}`);
const font = new Uint8Array(await reply.arrayBuffer());
setFont(font);                         // gọi lại sau mỗi startMap
```

- Phải là TTF hoặc OTF; WOFF và WOFF2 bị từ chối. Tệp ở đây nặng 132.948 byte, còn khoảng 52 KB khi máy chủ nén gzip và 45 KB với
  brotli. `python -m http.server` không nén.
- Tải font song song với module, đừng bắt bản đồ đợi: lô hiện trước, nhãn hiện khi font tới. Tải hỏng thì bản đồ chạy không có nhãn.
- Cỡ chữ đi theo bậc (12, 14, 16, 20, 24, 32, 48 dp), không trượt liên tục theo mức phóng. Engine dựng glyph đúng cỡ pixel nên chữ nét ở
  mọi bậc, nhưng mỗi cỡ là một bộ glyph mới trong bộ nhớ glyph có hạn. Muốn mượt hơn thì thêm bậc.
- Chữ đậm cần thêm tệp Bold; engine không làm đậm giả.

## Kiểm tay trên Chrome và Edge

Làm trên cả hai trình duyệt, cửa sổ thường (không ẩn), mở F12 xem Console. Ghi phiên bản trình duyệt, máy và GPU.

| # | Làm | Phải thấy |
|---|---|---|
| 1 | Mở trang | "Đang chạy.", ba dãy lô nằm trọn và ở giữa canvas, "lần 1: 60 lô", Console không có lỗi |
| 2 | Bấm một lô | Lô có viền vàng; "Lô vừa bấm" ghi mã và tình trạng. Lô góc trên bên trái là `A-1`, bên phải nó là `A-2` |
| 3 | Bấm khoảng trống giữa hai dãy | Viền vàng mất, "chỗ trống" |
| 4 | Nhấn trên một lô rồi kéo | Bản đồ đi theo, chỗ đã nắm luôn nằm dưới con trỏ; nhả ra thì "Lô vừa bấm" không đổi |
| 5 | Kéo ra ngoài canvas rồi nhả ở ngoài, đưa chuột trở lại | Lúc ở ngoài vẫn kéo được; trở lại thì bản đồ không còn dính theo chuột |
| 6 | Đặt con trỏ lên góc một lô, cuộn lên rồi cuộn xuống | Phóng to rồi thu nhỏ, góc đó đứng yên dưới con trỏ; trang không cuộn |
| 7 | Cuộn phần trang ngoài bản đồ sao cho bản đồ trượt tới dưới con trỏ; không nhúc nhích chuột, chờ một giây rồi cuộn tiếp | Phóng quanh đúng chỗ con trỏ, không quanh góc canvas hay chỗ cũ |
| 8 | Phóng, dịch rồi bấm vài lô | Mã vẫn đúng |
| 9 | Bấm "Đổi tình trạng" nhiều lần | Màu đổi, số lần gửi tăng, khung nhìn và lô đang chọn giữ nguyên, trang không tải lại |
| 10 | "Gửi 2.000 lô", rồi kéo và cuộn | Kéo và phóng trơn; ghi lại nếu thấy giật |
| 11 | "Gửi JSON hỏng" | "bị từ chối: lô thứ 1: thiếu số…" hoặc lý do tương tự; bản đồ không đổi |
| 12 | "Gửi danh sách rỗng", rồi "Gửi 60 lô" | Bản đồ trống, rồi hiện lại ở khung nhìn cũ |
| 13 | Kéo góc dưới bên phải của khung bản đồ; đổi cỡ cửa sổ trình duyệt | Lô không méo, điểm giữa giữ ở giữa; ở dòng "Canvas", hai cỡ khớp nhau (lệch nhiều nhất 1 pixel) |
| 14 | Ctrl + và Ctrl − (con trỏ ngoài bản đồ) tới 125, 150, 200 %; rồi đổi tỷ lệ màn hình của Windows, hoặc kéo cửa sổ sang màn hình có tỷ lệ khác | Cạnh lô nét, hai cỡ ở dòng "Canvas" vẫn khớp, bấm vẫn trúng |
| 15 | Touchpad: cuộn hai ngón; chụm hai ngón (nếu có) | Cả hai đều phóng quanh con trỏ; trang không cuộn hay tự phóng |
| 15b | Đặt con trỏ lên góc một lô, giữ `Ctrl` và lăn con lăn của chuột thật, từng nấc, cả hai chiều | Mỗi nấc phóng hoặc thu tối đa 1,28 lần, góc đó đứng yên dưới con trỏ; tỷ lệ phóng của trang không đổi |
| C1 | Các dòng C cần điện thoại, máy tính bảng hoặc màn cảm ứng (điện thoại cần trang qua `https`). Kéo một ngón; chạm nhanh một lô | Như chuột: bản đồ đi theo ngón; lô được chọn |
| C2 | Đặt hai ngón lên hai góc của một lô, xoè ra rồi chụm lại | Hai góc bám theo hai ngón, phóng quanh điểm giữa hai ngón; trang không phóng hay cuộn; không lô nào được chọn |
| C3 | Hai ngón cùng kéo, giữ nguyên khoảng cách | Bản đồ đi theo, tỷ lệ không đổi |
| C4 | Phóng tới mức lớn nhất, rồi vẫn kéo hai ngón dọc theo đường nối chúng | Bản đồ đi theo và không nhỏ dần |
| C5 | Đang chụm, nhấc một ngón, kéo ngón còn lại, rồi nhấc nó. Thử cả hai thứ tự nhấc | Bản đồ đứng yên từ lúc nhấc ngón đầu, không nhảy, không lô nào được chọn |
| C6 | Sau khi nhấc một ngón, đặt lại ngón đó ở chỗ khác rồi chụm tiếp | Tiếp tục từ chỗ đang đứng, không nhảy |
| C7 | Đang chụm, đặt thêm ngón thứ ba, kéo nó, rồi nhấc một trong hai ngón đầu | Ngón thứ ba không làm gì; sau đó chụm tiếp bằng hai ngón còn lại, không nhảy |
| C8 | Đang chụm thì kéo thanh thông báo xuống hoặc chuyển ứng dụng, rồi quay lại và kéo một ngón | Bản đồ không kẹt, kéo như C1 |
| C9 | Hai ngón đang đè trên bản đồ, nhờ người khác bấm nút gỡ bản đồ; nhấc tay, bấm mở lại rồi chụm | Bản đồ mở lại và phóng theo hai ngón như C2 |

### Gỡ, mở lại và bộ nhớ GPU

| # | Làm | Phải thấy |
|---|---|---|
| 16 | Bấm "Gỡ bản đồ" (thử cả ngay sau khi vừa kéo) | "Đã gỡ.", khung trống, trang cuộn bình thường, Console không có lỗi |
| 17 | "Mở lại" | "Đang chạy.", bản đồ và nhãn hiện lại; bấm trúng lô, cuộn phóng đúng con trỏ |
| 18 | Mở Trình quản lý tác vụ của trình duyệt (Chrome: menu ⋮ → Công cụ khác → Trình quản lý tác vụ; Edge: Shift + Esc). Ghi "Dung lượng bộ nhớ" của dòng "Quy trình GPU" (GPU Process) và của thẻ này. Bấm "Thử 20 lần"; ghi lại hai số đó khi xong vòng 20 và một phút sau | Khung dưới trang ghi `"pass": true`: 20 thiết bị tạo, 20 huỷ, không còn hàm nghe, observer hay `requestAnimationFrame`, bộ nhớ wasm vòng 20 bằng vòng 5, không lỗi Console. Bộ nhớ của quy trình GPU một phút sau vòng 20 về quanh mức trước khi bấm (đọc số thế nào: xem dưới bảng) |
| 19 | Bấm "Mở lại" sau bước 18, rồi "Gỡ" và đợi một phút | Bộ nhớ GPU về gần mức lúc bản đồ chưa mở |
| 20 | Tải lại trang, bấm "Gỡ bản đồ" ngay khi còn "Đang xin GPU…" (khó kịp thì dùng Console: `macon.stopMap("macon")` ngay sau khi trang mở) | Thành "Đã gỡ.", không qua "Đang chạy." |
| 21 | Bản đồ đang chạy, gõ trong Console: `c = document.getElementById("macon"); c.remove()`; đợi 12 giây rồi gõ `c.dataset.maconState` | `"stopped"` |
| 22 | Console: `document.getElementById("frame").style.display = "none"`, đợi 30 giây, đặt lại `""` | Bản đồ vẫn chạy, không phải mở lại |
| 23 | Console: `document.body.append(document.getElementById("macon"))`, đợi 15 giây | Bản đồ vẫn chạy ở chỗ mới (cỡ có thể khác) |
| 24 | Console: `macon.stopMap("macon"); macon.startMap("macon")` trên cùng một dòng | Ném `Error` nói phải đợi `data-macon-state="stopped"`; trạng thái vẫn tới `stopped` |
| 25 | Tải lại trang. Console: `macon.stopMap("macon")`, đợi "Đã gỡ.", rồi `macon.startMap("macon")` trên chính canvas cũ; bấm "Gửi 60 lô" | Vẽ được trên canvas cũ. Không có nhãn, vì font chưa được gửi lại |

**Đọc số bộ nhớ ở bước 18.** Nút "Thử 20 lần" không nghỉ giữa hai vòng, còn quy trình GPU trả bộ nhớ trễ. Số ở vòng 20 cao hơn vòng 5 vì vậy
chưa phải là rò. Nhóm làm game đo ba lượt trên Edge 159 (chạy ẩn) với RTX 5060: bộ nhớ riêng của quy trình GPU tăng 22 tới 59 MB từ vòng 5 tới
vòng 20, rồi một phút sau lần gỡ cuối thì thấp hơn mức đầu. Muốn kết luận thì chọn một trong hai cách:

- Đợi một phút sau vòng 20 rồi mới đọc, và so với số ghi trước khi bấm.
- Tự gỡ và mở lại bằng hai nút, nghỉ ít nhất 1,5 giây giữa hai vòng. Bản đồ thật của game đo theo nhịp này qua 20 vòng thì bộ nhớ không tăng.

Chỉ coi là rò khi số vẫn cao sau một phút, và cao thêm sau mỗi lần bấm. Chưa biết phần trễ nằm ở engine hay ở trình duyệt.

### Chữ Việt

| # | Làm | Phải thấy |
|---|---|---|
| 26 | Mở trang, xem tab Network | Lô hiện trước hoặc cùng lúc với nhãn; "Font" ghi 132.948 byte |
| 27 | Phóng từ nhỏ nhất tới lớn nhất quanh nhãn "Bến Suối · Trạm y tế", ở tỷ lệ màn hình 100, 150 và 200 % | Đủ dấu (nhìn kỹ `ế`, `ố`, `ạ`) và nét ở mọi mức; chữ đổi cỡ theo bậc; không nháy, không mất chữ |
| 28 | Đổi tên tệp font trong `target/web_map`, tải lại trang | Một lỗi font ở Console, "Font: không có…", bản đồ vẫn chạy |
| 29 | Đặt lại tên; Network "Slow 3G", tắt cache, tải lại | Kéo và phóng được trong lúc chờ font |
| 30 | Vẫn "Slow 3G": "Gỡ" khi font đang tải, đợi font tải xong, "Mở lại" | Nhãn hiện đúng |
