//! Phép sinh nguồn shader có clip bo góc (T06). Việc wgpu nhận nguồn sinh ra kiểm ở `gpu/pipeline_tests.rs`.

use super::clipped_source;
use crate::gpu::pipeline::{LAYER_WGSL, PAINT_RECT_WGSL, PATH_WGSL, SHADOW_WGSL};
use crate::gpu::quads::EDGES_WGSL;

const RECT: &str = include_str!("../../rect.wgsl");
const CLIP: &str = include_str!("../../clip.wgsl");

/// Thân của hàm `name` trong `source`, từ `{` tới `}` đầu dòng.
fn body<'a>(source: &'a str, name: &str) -> &'a str {
    let head = format!("fn {name}(");
    let start = source
        .find(&head)
        .unwrap_or_else(|| panic!("thiếu hàm {name}"));
    let rest = &source[start + head.len()..];
    let end = rest.find("\n}").expect("hết hàm");
    &rest[..end]
}

/// Mọi shader: đúng một entry fragment thành hàm thường, phần còn lại giữ nguyên từng byte, rồi tới `clip.wgsl`; tệp có
/// `\n` hay `\r\n` đều được. Entry không có thì `None`.
#[test]
fn clipped_sources_replace_exactly_one_entry() {
    let shaders = [
        ("hình", RECT, "fs_main"),
        ("gradient", PAINT_RECT_WGSL, "fs_paint"),
        ("path", PATH_WGSL, "fs_path"),
        ("bóng", SHADOW_WGSL, "fs_shadow"),
        ("chữ", include_str!("../../text.wgsl"), "fs_main"),
        ("chữ màu", include_str!("../../text_color.wgsl"), "fs_main"),
        ("viewport", include_str!("../../blit.wgsl"), "fs_main"),
        ("lớp có hình", LAYER_WGSL, "fs_main"),
        ("ảnh", include_str!("../../image.wgsl"), "fs_image"),
        ("nhóm tứ giác", include_str!("../../quads.wgsl"), "fs_quads"),
        ("nhóm có cạnh riêng", EDGES_WGSL, "fs_quads_edges"),
    ];
    for (name, wgsl, entry) in shaders {
        let unix = wgsl.replace("\r\n", "\n");
        let windows = unix.replace('\n', "\r\n");
        for (ending, wgsl) in [("\\n", unix), ("\\r\\n", windows)] {
            let case = format!("{name}, {ending}");
            let out = clipped_source(&wgsl, entry).unwrap_or_else(|| panic!("{case}: không sinh"));
            assert_eq!(out.matches("fn clip_content(").count(), 1, "{case}");
            assert_eq!(out.matches("fn fs_clipped(").count(), 1, "{case}");
            assert_eq!(out.matches(&format!("fn {entry}(")).count(), 0, "{case}");
            let fragments = |s: &str| s.matches("@fragment").count();
            assert_eq!(
                fragments(&out),
                fragments(&wgsl) - 1 + fragments(CLIP),
                "{case}"
            );
            // Trước entry và từ thân của nó trở đi: từng byte như nguồn.
            let at = wgsl.find(&format!("fn {entry}(")).expect("entry");
            let before = wgsl[..at].trim_end().strip_suffix("@fragment");
            assert!(out.starts_with(before.expect("thuộc tính")), "{case}");
            let brace = at + wgsl[at..].find('{').expect("thân");
            assert!(out.contains(&wgsl[brace..]), "{case}: thân đổi");
            assert!(out.ends_with(CLIP), "{case}: thiếu clip.wgsl");
        }
    }
    assert!(clipped_source(RECT, "fs_missing").is_none());
}

/// V1: khoảng cách của clip là đúng phép tính của `rect.wgsl` (hai tên, vì hai tệp được ghép vào một module).
#[test]
fn clip_distance_is_the_rect_distance() {
    assert_eq!(
        body(CLIP, "clip_box_distance"),
        body(RECT, "rounded_box_distance")
    );
}
