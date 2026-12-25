# Ví dụ `web_map`: bản đồ 2D trong trang web

Trang HTML gửi danh sách lô đất (JSON) vào ứng dụng; ứng dụng vẽ bằng Macon Engine trên một `<canvas>`. Kéo để dịch, cuộn hoặc chụm hai ngón để
phóng, bấm một lô thì trang nhận mã của lô. Phần còn lại của trang là HTML thường. Dữ liệu do trang tự bịa.

Chạy trên web là **Experimental**. Ví dụ này đã được biên dịch cho web và kiểm phần tính toán bằng test, **chưa mở trong trình
duyệt nào**: danh sách kiểm tay ở dưới còn phải làm.

## Các tệp

| Tệp | Nội dung |
|---|---|
| `map.rs` | Đọc JSON, dịch, phóng, bấm trúng, dựng cảnh, hộp thư `Inbox`. Không biết gì về trình duyệt; `tests/web_map.rs` kiểm tệp này |
| `main.rs` | `App` nối `map.rs` với engine, và hai hàm cho trang gọi (`setLots`, `onLotClick`) |
| `index.html` | Trang: nút gửi dữ liệu, chỗ hiện lô vừa bấm |

## Dựng và chạy

Cần một lần: `rustup target add wasm32-unknown-unknown`, và `wasm-bindgen-cli` đúng phiên bản `wasm-bindgen` trong `Cargo.lock`
(hiện là `cargo install wasm-bindgen-cli --version 0.2.130 --locked`). Từ gốc repo:

```sh
cargo build -p macon-engine --example web_map --target wasm32-unknown-unknown --release --locked
wasm-bindgen --target web --no-typescript --out-dir target/web_map target/wasm32-unknown-unknown/release/examples/web_map.wasm
cp crates/macon-engine/examples/web_map/index.html target/web_map/
python -m http.server 8080 --bind 127.0.0.1 --directory target/web_map
```

Mở `http://localhost:8080/`. WebGPU cần `https` hoặc `localhost`; mở tệp trực tiếp (`file://`) không chạy.

Bản cửa sổ, với năm lô dựng sẵn: `cargo run -p macon-engine --example web_map`.

## Trang và ứng dụng nói chuyện thế nào

```js
import init, { setLots, onLotClick } from "./web_map.js";
await init();
onLotClick((id) => console.log(id));   // null khi bấm chỗ trống
setLots(JSON.stringify({ lots: [
  { id: "A-1", x: 0, y: 0, w: 5.5, h: 17, state: "free" },   // mét, y hướng xuống; state: free | held | sold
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

Giới hạn: mỗi khung dựng lại toạ độ của mọi lô trên CPU, đủ cho vài nghìn lô. Lô chỉ là hình chữ nhật không xoay, và bản đồ không
có chữ.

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
