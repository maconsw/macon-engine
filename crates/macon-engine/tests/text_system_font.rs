//! E-TXT2: font hệ thống theo tên (`TextSystem::system_font`), `is_monospace`, và nạp font không còn
//! chiếm họ generic khi hệ thống có font hệ thống. CPU thuần, không cần GPU hay cửa sổ.
//!
//! Chỉ hai ca kiểm font cụ thể (Consolas, Cascadia Mono) bị giới hạn ở Windows. Các ca còn lại chạy
//! mọi nền tảng (ca dùng `TextSystem::new()` cần máy có font hệ thống, không thì in
//! `SKIPPED`). Ca riêng Consolas thiếu font thì in `SKIPPED` (kể cả khi đặt `MACON_REQUIRE_GPU`);
//! ca QĐ-5 chấp nhận Cascadia Mono hoặc Consolas, và đặt `MACON_REQUIRE_GPU` thì thiếu cả hai là
//! lỗi.

use macon_engine::text::{FontFamily, TextStyle, TextSystem};

const MONO: &[u8] = include_bytes!("fonts/MaconTestMono.ttf");

fn mono_style() -> TextStyle {
    TextStyle::new(16.0).with_family(FontFamily::Monospace)
}

/// Hệ thống chữ thật của máy; `None` (có in `SKIPPED`) nếu máy không có font nào.
fn system() -> Option<TextSystem> {
    match TextSystem::new() {
        Ok(system) => Some(system),
        Err(e) => {
            assert!(
                std::env::var_os("MACON_REQUIRE_GPU").is_none(),
                "MACON_REQUIRE_GPU set but no system fonts: {e}"
            );
            eprintln!("SKIPPED: {e}");
            None
        }
    }
}

/// Đơn cách tất định, chạy mọi nền tảng: font thử nghiệm có mọi advance bằng nhau.
#[test]
fn synthetic_mono_font_measures_iiii_like_mmmm() {
    let mut text = TextSystem::with_font_data(MONO.to_vec()).unwrap();
    let id = text.font_by_name("MaconTestMono").unwrap();
    assert_eq!(text.is_monospace(id), Some(true));
    assert_eq!(
        text.measure("iiii", &mono_style()),
        text.measure("MMMM", &mono_style())
    );
    // Hệ thống không có font hệ thống: không tìm được gì bằng system_font.
    assert_eq!(text.system_font("MaconTestMono"), None);
}

#[test]
fn unknown_system_font_is_none_and_loading_a_font_keeps_sans() {
    let Some(mut text) = system() else { return };
    assert_eq!(text.system_font("No Such Family 7f3a"), None);
    let sans = TextStyle::new(16.0);
    let before = text.measure("iiii MMMM Việt", &sans);
    let id = text.load_font(MONO.to_vec()).unwrap();
    // Trước đây font nạp đầu tiên chiếm luôn sans; nay chỉ đổi khi app gọi set_generic.
    assert_eq!(text.measure("iiii MMMM Việt", &sans), before);
    text.set_generic(FontFamily::Monospace, id).unwrap();
    assert_eq!(
        text.measure("iiii", &mono_style()),
        text.measure("MMMM", &mono_style())
    );
    assert_eq!(text.measure("iiii MMMM Việt", &sans), before);
}

#[cfg(windows)]
#[test]
fn consolas_by_name_becomes_the_monospace_generic() {
    let Some(mut text) = system() else { return };
    // Thiếu riêng Consolas không phải lỗi (ADR 0016 §6 E-TXT2 (5): in `SKIPPED`), kể cả khi đặt
    // `MACON_REQUIRE_GPU`: máy chỉ có Cascadia Mono vẫn thoả QĐ-5, ca đó do test bên dưới kiểm.
    let Some(id) = text.system_font("Consolas") else {
        eprintln!("SKIPPED: Consolas is not installed");
        return;
    };
    assert_eq!(text.system_font("Consolas"), Some(id));
    assert_eq!(text.font_by_name("Consolas"), Some(id));
    assert_eq!(text.is_monospace(id), Some(true));
    // Font hệ thống không tính vào ngân sách byte font.
    assert_eq!(text.stats().font_bytes, 0);
    text.set_generic(FontFamily::Monospace, id).unwrap();
    let style = mono_style();
    assert_eq!(text.measure("iiii", &style), text.measure("MMMM", &style));
    assert!(text.measure("iiii", &style).width > 0.0);
    let layout = text
        .layout_text("The quick brown fox 0123456789", &style, &[])
        .unwrap();
    assert_eq!(layout.glyph_report().fallback, 0);
    // Chế độ Strict cũng chấp nhận ASCII ở font này.
    text.set_font_config(
        macon_engine::text::FontConfig::default().with_mode(macon_engine::text::FontMode::Strict),
    )
    .unwrap();
    assert!(text.layout_text("fn main() {}", &style, &[]).is_ok());
}

/// QĐ-5: trên Windows `TextSystem::new()` tự đặt `Monospace` đơn cách (Cascadia Mono hoặc Consolas)
/// mà app không gọi `set_generic`; `Strict` cũng dùng được vì họ generic có font thật.
#[cfg(windows)]
#[test]
fn windows_default_monospace_is_monospaced_without_set_generic() {
    let Some(mut text) = system() else { return };
    if text.system_font("Cascadia Mono").is_none() && text.system_font("Consolas").is_none() {
        assert!(
            std::env::var_os("MACON_REQUIRE_GPU").is_none(),
            "MACON_REQUIRE_GPU set but neither Cascadia Mono nor Consolas is installed"
        );
        eprintln!("SKIPPED: neither Cascadia Mono nor Consolas is installed");
        return;
    }
    let style = mono_style();
    assert_eq!(text.measure("iiii", &style), text.measure("MMMM", &style));
    assert!(text.measure("iiii", &style).width > 0.0);
    let layout = text
        .layout_text("The quick brown fox 0123456789", &style, &[])
        .unwrap();
    assert_eq!(layout.glyph_report().fallback, 0);
    text.set_font_config(
        macon_engine::text::FontConfig::default().with_mode(macon_engine::text::FontMode::Strict),
    )
    .unwrap();
    assert!(text.layout_text("fn main() {}", &style, &[]).is_ok());
}
