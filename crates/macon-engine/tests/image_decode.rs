//! E5.3 (phần CPU): giải mã PNG có giới hạn. Không cần GPU. Mỗi lỗi là `Err`, không panic.

use macon_engine::Error;
use macon_engine::graphics::image::{DecodeLimits, DecodedImage, decode_png};

fn encode(
    width: u32,
    height: u32,
    color: png::ColorType,
    depth: png::BitDepth,
    data: &[u8],
    palette: Option<(&[u8], &[u8])>,
) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(color);
    encoder.set_depth(depth);
    if let Some((plte, trns)) = palette {
        encoder.set_palette(plte.to_vec());
        if !trns.is_empty() {
            encoder.set_trns(trns.to_vec());
        }
    }
    let mut writer = encoder.write_header().expect("header");
    writer.write_image_data(data).expect("data");
    writer.finish().expect("finish");
    out
}

fn decode(bytes: &[u8]) -> Result<DecodedImage, Error> {
    decode_png(bytes, &DecodeLimits::default())
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// Đổi kích thước khai báo trong IHDR và tính lại CRC (header nhỏ, dữ liệu thật rất nhỏ).
fn with_declared_size(mut png_bytes: Vec<u8>, width: u32, height: u32) -> Vec<u8> {
    png_bytes[16..20].copy_from_slice(&width.to_be_bytes());
    png_bytes[20..24].copy_from_slice(&height.to_be_bytes());
    let crc = crc32(&png_bytes[12..29]);
    png_bytes[29..33].copy_from_slice(&crc.to_be_bytes());
    png_bytes
}

#[test]
fn rgba8_is_decoded_unchanged() {
    let pixels = [255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 0, 10, 20, 30, 40];
    let png = encode(
        2,
        2,
        png::ColorType::Rgba,
        png::BitDepth::Eight,
        &pixels,
        None,
    );
    let image = decode(&png).expect("decode");
    assert_eq!((image.width(), image.height()), (2, 2));
    assert_eq!(image.rgba(), pixels);
}

#[test]
fn rgb_gets_opaque_alpha() {
    let png = encode(
        2,
        1,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
        &[1, 2, 3, 4, 5, 6],
        None,
    );
    assert_eq!(
        decode(&png).expect("decode").rgba(),
        [1, 2, 3, 255, 4, 5, 6, 255]
    );
}

#[test]
fn grayscale_and_gray_alpha_expand_to_rgba() {
    let gray = encode(
        2,
        1,
        png::ColorType::Grayscale,
        png::BitDepth::Eight,
        &[7, 200],
        None,
    );
    assert_eq!(
        decode(&gray).expect("decode").rgba(),
        [7, 7, 7, 255, 200, 200, 200, 255]
    );
    let ga = encode(
        2,
        1,
        png::ColorType::GrayscaleAlpha,
        png::BitDepth::Eight,
        &[9, 100, 50, 0],
        None,
    );
    assert_eq!(
        decode(&ga).expect("decode").rgba(),
        [9, 9, 9, 100, 50, 50, 50, 0]
    );
}

#[test]
fn low_bit_depth_grayscale_is_scaled_to_8_bits() {
    // 1 bit: pixel 1 = trắng, 0 = đen; hàng 8 pixel = 1 byte.
    let one = encode(
        8,
        1,
        png::ColorType::Grayscale,
        png::BitDepth::One,
        &[0b1010_0000],
        None,
    );
    let image = decode(&one).expect("decode");
    let gray: Vec<u8> = image.rgba().chunks(4).map(|p| p[0]).collect();
    assert_eq!(gray, [255, 0, 255, 0, 0, 0, 0, 0]);
    // 2 bit: giá trị 0..3 thành 0, 85, 170, 255.
    let two = encode(
        4,
        1,
        png::ColorType::Grayscale,
        png::BitDepth::Two,
        &[0b0001_1011],
        None,
    );
    let gray: Vec<u8> = decode(&two)
        .expect("decode")
        .rgba()
        .chunks(4)
        .map(|p| p[0])
        .collect();
    assert_eq!(gray, [0, 85, 170, 255]);
}

#[test]
fn palette_with_transparency_expands() {
    let plte = [255, 0, 0, 0, 255, 0, 0, 0, 255];
    let trns = [255, 128];
    let png = encode(
        3,
        1,
        png::ColorType::Indexed,
        png::BitDepth::Eight,
        &[0, 1, 2],
        Some((&plte, &trns)),
    );
    assert_eq!(
        decode(&png).expect("decode").rgba(),
        [255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 255]
    );
}

#[test]
fn palette_without_transparency_is_opaque() {
    let plte = [10, 20, 30];
    let png = encode(
        1,
        1,
        png::ColorType::Indexed,
        png::BitDepth::Eight,
        &[0],
        Some((&plte, &[])),
    );
    assert_eq!(decode(&png).expect("decode").rgba(), [10, 20, 30, 255]);
}

#[test]
fn sixteen_bit_uses_the_high_byte() {
    let rgba16 = [0xAB, 0xCD, 0x12, 0x34, 0xFF, 0xFF, 0x80, 0x00];
    let png = encode(
        1,
        1,
        png::ColorType::Rgba,
        png::BitDepth::Sixteen,
        &rgba16,
        None,
    );
    assert_eq!(
        decode(&png).expect("decode").rgba(),
        [0xAB, 0x12, 0xFF, 0x80]
    );
    let gray16 = [0xAB, 0xCD];
    let png = encode(
        1,
        1,
        png::ColorType::Grayscale,
        png::BitDepth::Sixteen,
        &gray16,
        None,
    );
    assert_eq!(
        decode(&png).expect("decode").rgba(),
        [0xAB, 0xAB, 0xAB, 255]
    );
}

#[test]
fn not_a_png_empty_and_truncated_are_errors() {
    assert!(matches!(decode(&[]), Err(Error::Image(_))));
    assert!(matches!(
        decode(b"this is definitely not a png"),
        Err(Error::Image(_))
    ));
    let pixels = vec![200u8; 64 * 64 * 4];
    let png = encode(
        64,
        64,
        png::ColorType::Rgba,
        png::BitDepth::Eight,
        &pixels,
        None,
    );
    // Cắt trong IEND (sau khi dữ liệu ảnh đã đủ) vẫn giải mã được: pixel không thiếu gì.
    for cut in [8, 20, 33, png.len() / 2, png.len() - 13] {
        assert!(
            decode(&png[..cut]).is_err(),
            "cut at {cut} of {}",
            png.len()
        );
    }
}

#[test]
fn bad_crc_is_an_error() {
    let png = encode(
        2,
        2,
        png::ColorType::Rgba,
        png::BitDepth::Eight,
        &[9; 16],
        None,
    );
    // Hỏng CRC của IHDR.
    let mut bad_header = png.clone();
    bad_header[29] ^= 0xff;
    assert!(matches!(decode(&bad_header), Err(Error::Image(_))));
    // Hỏng một byte trong dữ liệu IDAT.
    let mut bad_data = png;
    let at = bad_data.len() - 20;
    bad_data[at] ^= 0xff;
    assert!(decode(&bad_data).is_err());
}

#[test]
fn header_bomb_is_rejected_before_allocating() {
    let small = encode(
        1,
        1,
        png::ColorType::Rgba,
        png::BitDepth::Eight,
        &[0; 4],
        None,
    );
    // 60000 x 60000 RGBA = 14,4 GB khai báo trong vài chục byte.
    let bomb = with_declared_size(small.clone(), 60_000, 60_000);
    let limits = DecodeLimits::new(64 << 20, 100_000);
    assert!(matches!(decode_png(&bomb, &limits), Err(Error::Budget(_))));
    // Vượt cạnh tối đa.
    let wide = with_declared_size(small.clone(), 20_000, 1);
    assert!(matches!(
        decode_png(&wide, &DecodeLimits::new(u64::MAX, 16_384)),
        Err(Error::Budget(_))
    ));
    // Cả hai cạnh cực đại: tràn số hoặc vượt giới hạn, không panic/cấp phát.
    let max = with_declared_size(small, u32::MAX >> 1, u32::MAX >> 1);
    assert!(decode_png(&max, &DecodeLimits::new(u64::MAX, u32::MAX)).is_err());
}

#[test]
fn zero_declared_size_is_an_error() {
    let small = encode(
        1,
        1,
        png::ColorType::Rgba,
        png::BitDepth::Eight,
        &[0; 4],
        None,
    );
    assert!(decode(&with_declared_size(small.clone(), 0, 1)).is_err());
    assert!(decode(&with_declared_size(small, 1, 0)).is_err());
}

#[test]
fn byte_limit_counts_decoder_buffer_plus_rgba_conversion() {
    // RGB 100x100: bộ đệm 30.000 B + RGBA 40.000 B = 70.000 B đỉnh.
    let png = encode(
        100,
        100,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
        &vec![5u8; 100 * 100 * 3],
        None,
    );
    assert!(decode_png(&png, &DecodeLimits::new(70_000, 1000)).is_ok());
    assert!(matches!(
        decode_png(&png, &DecodeLimits::new(69_999, 1000)),
        Err(Error::Budget(_))
    ));
    // RGBA 100x100: giải mã thẳng vào bộ đệm cuối, 40.000 B.
    let rgba = encode(
        100,
        100,
        png::ColorType::Rgba,
        png::BitDepth::Eight,
        &vec![5u8; 100 * 100 * 4],
        None,
    );
    assert!(decode_png(&rgba, &DecodeLimits::new(40_000, 1000)).is_ok());
    assert!(matches!(
        decode_png(&rgba, &DecodeLimits::new(39_999, 1000)),
        Err(Error::Budget(_))
    ));
}

#[test]
fn decoded_image_constructor_rejects_wrong_sizes() {
    assert!(DecodedImage::from_rgba8(2, 2, vec![0; 16]).is_ok());
    assert!(matches!(
        DecodedImage::from_rgba8(2, 2, vec![0; 12]),
        Err(Error::InvalidSize(_))
    ));
    assert!(matches!(
        DecodedImage::from_rgba8(0, 5, Vec::new()),
        Err(Error::InvalidSize(_))
    ));
    assert!(DecodedImage::from_rgba8(u32::MAX, u32::MAX, Vec::new()).is_err());
}

#[test]
fn garbage_after_valid_header_never_panics() {
    let png = encode(
        16,
        16,
        png::ColorType::Rgba,
        png::BitDepth::Eight,
        &[3; 16 * 16 * 4],
        None,
    );
    // Vét cạn: đảo từng byte một; kết quả chỉ được là Ok hoặc Err, không panic.
    for at in 0..png.len() {
        let mut corrupted = png.clone();
        corrupted[at] ^= 0x5a;
        let _ = decode(&corrupted);
    }
}
