//! E5.3 (phần CPU): giải mã PNG có giới hạn. Không cần GPU. Mỗi lỗi là `Err`, không panic.

use macon_engine::Error;
use macon_engine::graphics::image::{
    DEFAULT_MAX_WORKSPACE_BYTES, DecodeLimits, DecodedImage, decode_png,
    estimated_decoder_workspace_bytes,
};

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

/// Bộ đệm RGBA8 được cấp một lần và bộ giải mã mở rộng tại chỗ, nên đỉnh bộ nhớ ảnh là đúng
/// `width * height * 4` cho MỌI kiểu màu: giới hạn bằng đúng con số đó phải đủ, thiếu 1 byte thì từ chối
/// (trước khi cấp phát). Trước đây giới hạn phải cộng thêm cả bộ đệm nguồn (30.000 B cho RGB 100x100).
#[test]
fn byte_limit_is_exactly_the_rgba_image_size_for_every_colour_type() {
    let rgba_len = 100u64 * 100 * 4;
    let plte: Vec<u8> = (0..=255u8).flat_map(|i| [i, 255 - i, i / 2]).collect();
    let cases: Vec<(&str, Vec<u8>)> = vec![
        (
            "rgb8",
            encode(
                100,
                100,
                png::ColorType::Rgb,
                png::BitDepth::Eight,
                &vec![5u8; 100 * 100 * 3],
                None,
            ),
        ),
        (
            "rgba8",
            encode(
                100,
                100,
                png::ColorType::Rgba,
                png::BitDepth::Eight,
                &vec![5u8; 100 * 100 * 4],
                None,
            ),
        ),
        (
            "gray8",
            encode(
                100,
                100,
                png::ColorType::Grayscale,
                png::BitDepth::Eight,
                &vec![5u8; 100 * 100],
                None,
            ),
        ),
        (
            "gray+alpha8",
            encode(
                100,
                100,
                png::ColorType::GrayscaleAlpha,
                png::BitDepth::Eight,
                &vec![5u8; 100 * 100 * 2],
                None,
            ),
        ),
        (
            "rgba16",
            encode(
                100,
                100,
                png::ColorType::Rgba,
                png::BitDepth::Sixteen,
                &vec![5u8; 100 * 100 * 8],
                None,
            ),
        ),
        (
            "palette8",
            encode(
                100,
                100,
                png::ColorType::Indexed,
                png::BitDepth::Eight,
                &vec![7u8; 100 * 100],
                Some((&plte, &[])),
            ),
        ),
    ];
    for (name, png) in cases {
        let image = decode_png(&png, &DecodeLimits::new(rgba_len, 1000))
            .unwrap_or_else(|e| panic!("{name} at the exact limit: {e}"));
        assert_eq!(image.rgba().len() as u64, rgba_len, "{name}");
        assert!(
            matches!(
                decode_png(&png, &DecodeLimits::new(rgba_len - 1, 1000)),
                Err(Error::Budget(_))
            ),
            "{name} one byte below the limit"
        );
    }
}

/// Vùng làm việc của bộ giải mã tỉ lệ với một hàng, không với cả ảnh: ảnh rất rộng vẫn giải mã được
/// với giới hạn đúng bằng kích thước RGBA8 của nó.
#[test]
fn wide_image_decodes_at_the_exact_limit() {
    let (w, h) = (16_384u32, 2u32);
    let png = encode(
        w,
        h,
        png::ColorType::Rgba,
        png::BitDepth::Sixteen,
        &vec![9u8; w as usize * h as usize * 8],
        None,
    );
    let limit = u64::from(w) * u64::from(h) * 4;
    let image = decode_png(&png, &DecodeLimits::new(limit, w)).expect("decode");
    assert_eq!(image.rgba().len() as u64, limit);
}

/// Mở rộng tại chỗ không được làm hỏng pixel: ảnh xám dốc đủ lớn, so từng pixel.
#[test]
fn in_place_expansion_keeps_every_pixel_of_a_large_image() {
    let (w, h) = (257u32, 129u32);
    let gray: Vec<u8> = (0..w * h).map(|i| (i % 251) as u8).collect();
    let png = encode(
        w,
        h,
        png::ColorType::Grayscale,
        png::BitDepth::Eight,
        &gray,
        None,
    );
    let image = decode(&png).expect("decode");
    for (i, px) in image.rgba().chunks(4).enumerate() {
        let v = gray[i];
        assert_eq!(px, [v, v, v, 255], "pixel {i}");
    }
    let rgb: Vec<u8> = (0..w * h * 3).map(|i| (i % 253) as u8).collect();
    let png = encode(w, h, png::ColorType::Rgb, png::BitDepth::Eight, &rgb, None);
    let image = decode(&png).expect("decode");
    for (i, px) in image.rgba().chunks(4).enumerate() {
        assert_eq!(
            px,
            [rgb[i * 3], rgb[i * 3 + 1], rgb[i * 3 + 2], 255],
            "pixel {i}"
        );
    }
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

fn rgba_png(width: u32, height: u32) -> Vec<u8> {
    encode(
        width,
        height,
        png::ColorType::Rgba,
        png::BitDepth::Eight,
        &vec![7u8; width as usize * height as usize * 4],
        None,
    )
}

/// Hai ngân sách tách biệt: đầu ra (`max_decoded_bytes`) và vùng làm việc (`max_workspace_bytes`).
/// Đủ ngân sách này mà thiếu ngân sách kia vẫn bị từ chối, và thiếu vùng làm việc được báo là vùng
/// làm việc.
#[test]
fn output_and_workspace_budgets_are_independent() {
    let (w, h) = (100u32, 10u32);
    let png = rgba_png(w, h);
    let output = u64::from(w) * u64::from(h) * 4;
    let workspace = estimated_decoder_workspace_bytes(w);
    let exact = DecodeLimits::new(output, 1000).with_max_workspace_bytes(workspace);
    assert_eq!(exact.total_budget_bytes(), output + workspace);
    assert!(decode_png(&png, &exact).is_ok(), "exact budgets are enough");

    // Thiếu vùng làm việc 1 byte, đầu ra dư: từ chối, và nói rõ là vùng làm việc.
    let tight_workspace = exact.with_max_workspace_bytes(workspace - 1);
    match decode_png(&png, &tight_workspace) {
        Err(Error::Budget(message)) => assert!(message.contains("workspace"), "{message}"),
        other => panic!("expected a workspace budget error, got {other:?}"),
    }
    // Thiếu đầu ra 1 byte, vùng làm việc dư.
    let tight_output = DecodeLimits::new(output - 1, 1000).with_max_workspace_bytes(u64::MAX);
    match decode_png(&png, &tight_output) {
        Err(Error::Budget(message)) => assert!(message.contains("decoded"), "{message}"),
        other => panic!("expected an output budget error, got {other:?}"),
    }
}

#[test]
fn default_workspace_budget_is_documented_and_covers_the_default_dimension() {
    let limits = DecodeLimits::default();
    assert_eq!(limits.max_workspace_bytes, DEFAULT_MAX_WORKSPACE_BYTES);
    assert!(estimated_decoder_workspace_bytes(limits.max_dimension) <= limits.max_workspace_bytes);
    assert_eq!(
        limits.total_budget_bytes(),
        limits.max_decoded_bytes + limits.max_workspace_bytes
    );
    // Cấu hình cực đại không tràn.
    let huge = DecodeLimits::new(u64::MAX, 1).with_max_workspace_bytes(u64::MAX);
    assert_eq!(huge.total_budget_bytes(), u64::MAX);
}

/// Vùng làm việc theo công thức phải đủ cho bộ giải mã thật, ở mọi kiểu màu và độ sâu: tìm giới hạn
/// `Limits::bytes` NHỎ NHẤT mà `png` còn giải mã được (tìm nhị phân) và so với công thức. Số đo in
/// ra (`--nocapture`) để ghi vào mô tả PR.
#[test]
fn png_decoder_never_needs_more_than_the_granted_workspace() {
    use png::{BitDepth, ColorType};
    let cases = [
        (ColorType::Grayscale, BitDepth::One),
        (ColorType::Grayscale, BitDepth::Eight),
        (ColorType::GrayscaleAlpha, BitDepth::Eight),
        (ColorType::Rgb, BitDepth::Eight),
        (ColorType::Rgba, BitDepth::Eight),
        (ColorType::Rgba, BitDepth::Sixteen),
    ];
    for width in [1u32, 100, 4096] {
        for (color, depth) in cases {
            let bits = depth as usize * color.samples();
            let row = (width as usize * bits).div_ceil(8);
            let png = encode(width, 3, color, depth, &vec![5u8; row * 3], None);
            let works = |bytes: usize| -> bool {
                let mut decoder = png::Decoder::new(std::io::Cursor::new(&png));
                decoder.set_transformations(
                    png::Transformations::EXPAND | png::Transformations::STRIP_16,
                );
                decoder.set_limits(png::Limits { bytes });
                let Ok(mut reader) = decoder.read_info() else {
                    return false;
                };
                let Some(size) = reader.output_buffer_size() else {
                    return false;
                };
                reader.next_frame(&mut vec![0u8; size]).is_ok()
            };
            let granted = usize::try_from(estimated_decoder_workspace_bytes(width)).expect("fits");
            assert!(
                works(granted),
                "{color:?} {depth:?} width {width}: granted {granted} fails"
            );
            let (mut low, mut high) = (0usize, granted);
            while low < high {
                let mid = (low + high) / 2;
                if works(mid) {
                    high = mid;
                } else {
                    low = mid + 1;
                }
            }
            eprintln!(
                "workspace width {width:>4} {color:?}/{depth:?}: png needs {low} B, granted {granted} B"
            );
            assert!(low <= granted);
        }
    }
}

/// Cấp phát bộ đệm đầu ra thất bại là `Err(Budget)`, không abort. 2^20 x (2^32 - 1) RGBA8 là gần 2^54
/// byte, vượt không gian địa chỉ: `try_reserve_exact` phải trả lỗi (trước đây `vec![0; n]` abort).
#[test]
fn output_allocation_failure_is_an_error_not_an_abort() {
    if usize::BITS < 64 {
        return; // 32 bit: `to_usize` đã từ chối trước đó, cùng loại lỗi.
    }
    let small = rgba_png(1, 1);
    let bomb = with_declared_size(small, 1 << 20, u32::MAX);
    let limits = DecodeLimits::new(u64::MAX, u32::MAX).with_max_workspace_bytes(u64::MAX);
    match decode_png(&bomb, &limits) {
        Err(Error::Budget(message)) => assert!(message.contains("cannot allocate"), "{message}"),
        other => panic!("expected an allocation budget error, got {other:?}"),
    }
}
