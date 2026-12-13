//! Tiêu đề cửa sổ: lọc chuỗi không tin cậy và quyết định "đổi thì áp". Hàm thuần, không biết `winit`, nên
//! test không cần cửa sổ.

use unicode_segmentation::UnicodeSegmentation;

/// Số ký tự Unicode (scalar value) tối đa của một tiêu đề sau khi lọc.
pub(crate) const MAX_TITLE_CHARS: usize = 1024;

/// Số ký tự đầu vào tối đa được DUYỆT (kể cả ký tự sẽ bị lọc). Chuỗi toàn ký tự bị cấm không bao giờ chạm
/// ngưỡng [`MAX_TITLE_CHARS`], nên cần giới hạn riêng để chi phí không tăng theo độ dài đầu vào. Phần đầu vào
/// sau ngưỡng này bị bỏ.
pub(crate) const MAX_TITLE_SCAN_CHARS: usize = 8 * MAX_TITLE_CHARS;

/// Ký tự bị loại khỏi tiêu đề: điều khiển C0/C1 (gồm `\x1b`, `\n`, `\r`, `\t`, DEL), dấu phân tách dòng và
/// đoạn U+2028/2029, và các ký tự định dạng hai chiều (U+061C, U+200E, U+200F, U+202A..202E, U+2066..2069)
/// vốn có thể đảo thứ tự hiển thị để giả mạo tiêu đề.
fn is_forbidden(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{2028}'
                | '\u{2029}'
                | '\u{061C}'
                | '\u{200E}'
                | '\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2066}'..='\u{2069}'
        )
}

/// Lọc tiêu đề từ nguồn không tin cậy (vd. OSC 0/2 của chương trình chạy trong terminal): bỏ ký tự bị cấm
/// (xem [`is_forbidden`]; ký tự bị bỏ, không thay bằng khoảng trắng), rồi cắt còn tối đa
/// [`MAX_TITLE_CHARS`] ký tự Unicode. Chỗ cắt luôn là ranh giới grapheme: một cụm bị cắt ngang thì bỏ
/// nguyên cụm, nên không còn dấu tổ hợp hay nửa chuỗi emoji lẻ ở cuối. Chi phí bị chặn: duyệt tối đa
/// [`MAX_TITLE_SCAN_CHARS`] ký tự đầu vào (kể cả ký tự bị lọc) và dừng ngay khi đã giữ
/// `MAX_TITLE_CHARS + 1` ký tự; phần đầu vào còn lại không được đọc.
pub(crate) fn sanitize_title(title: &str) -> String {
    sanitize_chars(title.chars())
}

/// Lõi của [`sanitize_title`] trên một iterator ký tự, để test đếm được số ký tự thật sự bị kéo ra.
fn sanitize_chars(chars: impl Iterator<Item = char>) -> String {
    let mut kept: String = String::new();
    let mut count = 0usize;
    for c in chars
        .take(MAX_TITLE_SCAN_CHARS)
        .filter(|&c| !is_forbidden(c))
    {
        kept.push(c);
        count += 1;
        if count > MAX_TITLE_CHARS {
            break;
        }
    }
    if count <= MAX_TITLE_CHARS {
        return kept;
    }
    // `kept` có MAX_TITLE_CHARS + 1 ký tự. Cụm cuối có thể còn kéo dài sang phần đã bỏ, nên bỏ nguyên cụm
    // đó: phần giữ lại luôn dài tối đa MAX_TITLE_CHARS và kết thúc đúng ranh giới cụm.
    let cut = kept
        .grapheme_indices(true)
        .next_back()
        .map_or(0, |(start, _)| start);
    kept.truncate(cut);
    kept
}

/// Chuyển lệnh đổi tiêu đề của ứng dụng sang cửa sổ: gọi `set` đúng một lần với tiêu đề mới nếu có lệnh và
/// tiêu đề khác `last` (tiêu đề đã áp lần gần nhất, được cập nhật), ngược lại không gọi (tránh gọi hệ điều
/// hành vô ích). `requested` là lệnh sau sự kiện (đã lọc). `set` là chỗ gọi cửa sổ thật; test thay bằng bộ
/// ghi lời gọi.
pub(crate) fn apply_title(
    last: &mut Option<String>,
    requested: Option<String>,
    set: impl FnOnce(&str),
) {
    let Some(title) = requested else {
        return;
    };
    if last.as_deref() == Some(title.as_str()) {
        return;
    }
    set(last.insert(title).as_str());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_and_vietnamese_titles_pass_through() {
        assert_eq!(sanitize_title("Terminal - ~/src"), "Terminal - ~/src");
        assert_eq!(
            sanitize_title("Việt Nam: Tiếng Việt"),
            "Việt Nam: Tiếng Việt"
        );
        assert_eq!(sanitize_title(""), "");
    }

    #[test]
    fn escape_and_newline_are_removed() {
        assert_eq!(sanitize_title("a\x1b[31mb\nc\r\td\x7f"), "a[31mbcd");
        assert_eq!(sanitize_title("\x1b]0;x\x07"), "]0;x");
    }

    #[test]
    fn c1_controls_and_separators_are_removed() {
        // U+0080..U+009F gồm CSI (U+009B) và OSC (U+009D); U+2028/2029 là dấu ngắt dòng/đoạn.
        assert_eq!(sanitize_title("a\u{9b}b\u{9d}c\u{85}d"), "abcd");
        assert_eq!(sanitize_title("a\u{2028}b\u{2029}c"), "abc");
    }

    #[test]
    fn bidi_formatting_characters_are_removed() {
        let spoof =
            "txt\u{202E}gpj.exe\u{202C} \u{2066}x\u{2069}\u{202A}\u{202B}\u{202D}\u{2067}\u{2068}";
        assert_eq!(sanitize_title(spoof), "txtgpj.exe x");
        assert_eq!(sanitize_title("a\u{200E}b\u{200F}c\u{61C}d"), "abcd");
    }

    #[test]
    fn zero_width_joiner_in_emoji_is_kept() {
        let family = "👨\u{200D}👩\u{200D}👧";
        assert_eq!(sanitize_title(family), family);
    }

    #[test]
    fn exactly_the_limit_is_kept_in_full() {
        let s = "\u{e9}".repeat(MAX_TITLE_CHARS);
        assert_eq!(sanitize_title(&s), s);
    }

    #[test]
    fn longer_titles_are_cut_at_a_char_boundary() {
        // Ký tự 2 byte (é) và 3 byte (ệ, dựng sẵn): cắt không được giữa byte.
        for ch in ["a", "\u{e9}", "\u{1ec7}", "\u{1f600}"] {
            let s = ch.repeat(MAX_TITLE_CHARS + 50);
            let out = sanitize_title(&s);
            assert_eq!(out.chars().count(), MAX_TITLE_CHARS, "{ch}");
            assert_eq!(out, ch.repeat(MAX_TITLE_CHARS), "{ch}");
        }
    }

    #[test]
    fn cut_never_splits_a_grapheme_cluster() {
        // "e" + dấu mũ tổ hợp (2 ký tự một cụm) đúng chỗ cắt: bỏ nguyên cụm, không để lại chữ trần.
        let mut s = "a".repeat(MAX_TITLE_CHARS - 1);
        s.push_str("e\u{302}tail");
        let out = sanitize_title(&s);
        assert_eq!(out, "a".repeat(MAX_TITLE_CHARS - 1));
        // Cụm kết thúc đúng giới hạn thì được giữ nguyên.
        let mut s = "a".repeat(MAX_TITLE_CHARS - 2);
        s.push_str("e\u{302}tail");
        let out = sanitize_title(&s);
        assert_eq!(out.chars().count(), MAX_TITLE_CHARS);
        assert!(out.ends_with("e\u{302}"));
        // Emoji ZWJ nửa chừng cũng bỏ nguyên cụm.
        let mut s = "a".repeat(MAX_TITLE_CHARS - 2);
        s.push_str("👨\u{200D}👩");
        let out = sanitize_title(&s);
        assert_eq!(out, "a".repeat(MAX_TITLE_CHARS - 2));
    }

    /// Chạy `sanitize_chars` trên `source` và trả về (kết quả, số ký tự đã bị kéo ra khỏi nguồn).
    fn sanitize_counting(source: impl Iterator<Item = char>) -> (String, usize) {
        let mut pulled = 0usize;
        let out = sanitize_chars(source.inspect(|_| pulled += 1));
        (out, pulled)
    }

    #[test]
    fn huge_valid_input_stops_right_after_the_limit() {
        let (out, pulled) = sanitize_counting(std::iter::repeat_n('x', 10_000_000));
        assert_eq!(out.chars().count(), MAX_TITLE_CHARS);
        assert_eq!(
            pulled,
            MAX_TITLE_CHARS + 1,
            "chỉ đọc một ký tự quá giới hạn"
        );
    }

    #[test]
    fn huge_all_forbidden_input_is_scan_bounded() {
        // Không ký tự nào được giữ nên không bao giờ chạm MAX_TITLE_CHARS: chỉ ngưỡng duyệt chặn được.
        let (out, pulled) = sanitize_counting(std::iter::repeat_n('\x1b', 10_000_000));
        assert_eq!(out, "");
        assert_eq!(pulled, MAX_TITLE_SCAN_CHARS);
    }

    #[test]
    fn scan_bound_leaves_room_for_a_long_run_of_forbidden_characters() {
        let s = format!("{}{}", "\x1b".repeat(5000), "b".repeat(MAX_TITLE_CHARS));
        const { assert!(5000 + MAX_TITLE_CHARS <= MAX_TITLE_SCAN_CHARS) };
        assert_eq!(sanitize_title(&s), "b".repeat(MAX_TITLE_CHARS));
    }

    #[test]
    fn input_beyond_the_scan_budget_is_ignored() {
        let s = format!("{}tail", "\x1b".repeat(MAX_TITLE_SCAN_CHARS));
        assert_eq!(sanitize_title(&s), "");
    }

    /// Bộ ghi lời gọi thay cho `Window::set_title`.
    fn apply_recording(last: &mut Option<String>, requested: Option<String>) -> Vec<String> {
        let mut calls = Vec::new();
        apply_title(last, requested, |t| calls.push(t.to_string()));
        calls
    }

    #[test]
    fn apply_only_when_the_title_changes() {
        let mut last = Some("a".to_string());
        // Không có lệnh: không gọi, `last` giữ nguyên.
        assert!(apply_recording(&mut last, None).is_empty());
        assert_eq!(last.as_deref(), Some("a"));
        // Trùng: không gọi.
        assert!(apply_recording(&mut last, Some("a".into())).is_empty());
        // Khác: gọi một lần và ghi nhớ.
        assert_eq!(apply_recording(&mut last, Some("b".into())), ["b"]);
        assert_eq!(last.as_deref(), Some("b"));
        assert!(apply_recording(&mut last, Some("b".into())).is_empty());
        // Quay lại giá trị cũ vẫn là một thay đổi.
        assert_eq!(apply_recording(&mut last, Some("a".into())), ["a"]);
    }

    #[test]
    fn first_title_applies_when_nothing_was_applied_before() {
        let mut last = None;
        assert_eq!(apply_recording(&mut last, Some(String::new())), [""]);
        assert!(apply_recording(&mut last, Some(String::new())).is_empty());
    }
}
