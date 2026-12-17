//! So ảnh của bộ vẽ với golden PNG ở `tests/golden`, trên adapter phần mềm và mặc định, ở `Msaa::Off` và `Msaa::X4` (WP-MSAA
//! 6.1: cùng tệp golden, cùng dung sai cho cả hai mức).

use std::path::{Path, PathBuf};

use macon_engine::graphics::msaa::Msaa;
use macon_engine::offscreen::Image;

use super::MsaaRenderer;

/// Đường dẫn golden `name` (tương đối với `tests/golden`).
pub fn golden_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden")
        .join(name)
}

/// Đọc PNG RGBA8.
pub fn read_png(path: &Path) -> Image {
    let file = std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .expect("png header");
    let mut rgba = vec![0; reader.output_buffer_size().expect("png size")];
    let info = reader.next_frame(&mut rgba).expect("png data");
    assert_eq!(
        info.color_type,
        png::ColorType::Rgba,
        "golden must be RGBA8"
    );
    rgba.truncate(info.buffer_size());
    Image {
        width: info.width,
        height: info.height,
        rgba,
    }
}

/// Bốn bộ vẽ của một ca golden: phần mềm và mặc định ở `Off`, rồi cùng thứ tự ở `X4`. `None`: không có adapter (đã
/// `skip_required`).
pub fn renderers() -> Option<[MsaaRenderer; 4]> {
    Some([
        MsaaRenderer::new(true, Msaa::Off)?,
        MsaaRenderer::new(false, Msaa::Off)?,
        MsaaRenderer::new(true, Msaa::X4)?,
        MsaaRenderer::new(false, Msaa::X4)?,
    ])
}

/// So ảnh mà `render` vẽ trên từng bộ của [`renderers`] với golden `name`: mỗi kênh lệch tối đa `tolerance`. In lệch lớn
/// nhất; ở `X4` in thêm số pixel khác ảnh `Off` của cùng adapter. `MACON_UPDATE_GOLDEN=1` ghi lại golden từ adapter phần
/// mềm ở `Off` (ổn định hơn GPU thật), không bao giờ từ `X4`.
pub fn check(
    renderers: &mut [MsaaRenderer; 4],
    name: &str,
    tolerance: u8,
    mut render: impl FnMut(&mut MsaaRenderer) -> Image,
) {
    let images = renderers.each_mut().map(|r| (r.label(), render(r)));
    let path = golden_path(name);
    if std::env::var_os("MACON_UPDATE_GOLDEN").is_some() {
        std::fs::create_dir_all(path.parent().expect("parent")).expect("create golden dir");
        images[0].1.write_png(&path).expect("write golden");
        eprintln!("UPDATED {}", path.display());
    }
    let golden = read_png(&path);
    for (i, (label, image)) in images.iter().enumerate() {
        let diff = image
            .max_channel_diff(&golden)
            .unwrap_or_else(|| panic!("{label}: size differs from golden {name}"));
        let against_off = i.checked_sub(2).map_or_else(String::new, |off| {
            let differing = differing_pixels(image, &images[off].1);
            format!(", {differing} pixels differ from Msaa::Off")
        });
        eprintln!("MEASURED {name} {label}: max channel diff {diff}/255{against_off}");
        assert!(
            diff <= tolerance,
            "{label} differs from {name} by {diff}/255 (tolerance {tolerance})"
        );
    }
}

/// Số pixel khác byte giữa hai ảnh cùng cỡ.
fn differing_pixels(a: &Image, b: &Image) -> usize {
    let pixels = |image: &Image| image.rgba.as_chunks::<4>().0.to_vec();
    let (a, b) = (pixels(a), pixels(b));
    assert_eq!(a.len(), b.len(), "cỡ ảnh");
    a.iter().zip(&b).filter(|(a, b)| a != b).count()
}
