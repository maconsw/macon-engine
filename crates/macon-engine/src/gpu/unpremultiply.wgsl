// Pass cuối của bề mặt `PostMultiplied` (ADR 0015 QĐ-8): đọc khung premultiplied tuyến tính từ đích trung
// gian (cùng định dạng với bề mặt), chia RGB cho alpha TRONG không gian tuyến tính rồi ghi lên bề mặt; với
// định dạng *Srgb, `textureLoad` giải mã và phần cứng mã hoá sRGB khi ghi (sau phép chia). `α = 0` ⇒ RGB = 0.
// Một tam giác phủ cả đích, pixel 1:1, không trộn.

@group(0) @binding(0) var frame: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    // Đỉnh (-1, -1), (3, -1), (-1, 3): phủ cả khung nhìn.
    let x = f32((index << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(index & 2u) * 2.0 - 1.0;
    return vec4(x, y, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let texel = textureLoad(frame, vec2<i32>(position.xy), 0);
    // Pixel trong suốt: RGB = 0, không chia cho 0 (0/0 là NaN).
    if texel.a <= 0.0 {
        return vec4(0.0);
    }
    // Premultiplied hợp lệ có `rgb <= a`; kẹp vì lượng tử hoá 8 bit có thể vượt 1 chút.
    return vec4(min(texel.rgb / texel.a, vec3(1.0)), texel.a);
}
