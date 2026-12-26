//! Bản phát hành không được mang đường dẫn tuyệt đối của máy build (issue #501).
//!
//! Test đọc tệp chạy của chính nó: tệp này liên kết engine, wgpu và cosmic-text, và dựng bằng profile `release` của
//! workspace. Bản debug không nằm trong phạm vi nên test bị bỏ qua ở đó. Chạy:
//! `cargo test -p macon-engine --release --test release_paths`.

use std::path::{Path, PathBuf};

use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
use macon_engine::text::TextSystem;

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle.as_bytes()))
}

/// Thư mục từ biến môi trường, hoặc `~/<fallback>` khi không đặt.
fn tool_home(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var).map_or_else(
        || std::env::home_dir().expect("home directory").join(fallback),
        PathBuf::from,
    )
}

/// Các gốc đường dẫn của máy build. Đọc lúc chạy: `env!` sẽ tự nhúng đường dẫn vào tệp chạy đang kiểm.
fn builder_roots(exe: &Path) -> Vec<(&'static str, PathBuf)> {
    let manifest = std::env::var_os("CARGO_MANIFEST_DIR").expect("run through cargo test");
    let workspace = Path::new(&manifest).ancestors().nth(2).expect("workspace");
    // Tính từ thư mục profile: bố cục bên dưới nó đổi theo bản cargo (`deps/`, hoặc `build/<gói>/<băm>/out/`).
    let target = exe
        .ancestors()
        .find(|dir| dir.ends_with("release"))
        .and_then(Path::parent)
        .expect("target directory");
    vec![
        ("workspace", workspace.to_path_buf()),
        ("target directory", target.to_path_buf()),
        ("cargo home", tool_home("CARGO_HOME", ".cargo")),
        ("rustup home", tool_home("RUSTUP_HOME", ".rustup")),
    ]
}

#[test]
#[cfg_attr(debug_assertions, ignore = "chỉ kiểm bản phát hành: thêm --release")]
fn release_binary_has_no_build_machine_paths() {
    // Giữ mã của engine và phụ thuộc trong tệp chạy; không gọi nên không cần GPU hay font.
    std::hint::black_box(OffscreenRenderer::new as fn(OffscreenConfig) -> _);
    std::hint::black_box(TextSystem::new as fn() -> _);

    let exe = std::env::current_exe().expect("current_exe");
    let bytes = std::fs::read(&exe).expect("read the test binary");

    // Đối chứng: thông báo panic của engine phải có mặt, nếu không thì phép tìm bên dưới không nói lên điều gì.
    assert!(
        contains(&bytes, "crates/macon-engine/src/")
            || contains(&bytes, r"crates\macon-engine\src\"),
        "the binary has no engine panic location: the check would prove nothing"
    );

    let leaked: Vec<String> = builder_roots(&exe)
        .into_iter()
        .filter(|(_, root)| {
            let root = root.to_str().expect("UTF-8 path");
            contains(&bytes, root) || contains(&bytes, &root.replace('\\', "/"))
        })
        // Chỉ nêu loại gốc, không in đường dẫn vào log.
        .map(|(kind, _)| kind.to_owned())
        .collect();
    assert!(
        leaked.is_empty(),
        "the release binary embeds build machine paths: {leaked:?}"
    );
}
