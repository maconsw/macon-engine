//! E6a.3: chỉ số byte/char/grapheme/UTF-16 và ranh giới từ. Hàm thuần, không GPU/font.

use macon_engine::text_index::*;

/// Tập chuỗi thử: Việt NFC/NFD, emoji ZWJ/cờ/màu da, CRLF, Thai, Devanagari, Ả Rập, Do Thái, CJK.
const SAMPLES: &[&str] = &[
    "",
    "a",
    "Ặữ Đế",
    "A\u{0323}\u{0306} u\u{031B}\u{0303} D\u{0111}e\u{0302}\u{0301}",
    "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} x",
    "\u{1F1FB}\u{1F1F3}\u{1F1FB}\u{1F1F3}",
    "\u{1F44D}\u{1F3FD}!",
    "a\r\nb\nc\r",
    "สวัสดีครับ",
    "नमस्ते दुनिया",
    "مرحبا بالعالم",
    "שלום עולם abc",
    "你好，世界",
    "\u{FEFF}\u{200B}x",
];

fn boundaries(text: &str) -> Vec<usize> {
    let mut out = vec![0];
    let mut at = 0;
    while let Some(next) = next_grapheme(text, at).unwrap() {
        out.push(next);
        at = next;
    }
    out
}

#[test]
fn known_grapheme_counts() {
    assert_eq!(grapheme_count(""), 0);
    // Một chữ + dấu tổ hợp (NFD) là MỘT grapheme, cũng như dạng NFC.
    for letter in ["\u{1EB6}", "\u{1EEF}", "\u{0110}", "\u{1EBF}"] {
        assert_eq!(grapheme_count(letter), 1, "{letter:?}");
    }
    assert_eq!(grapheme_count("A\u{0323}\u{0306}"), 1);
    assert_eq!(grapheme_count("e\u{0302}\u{0301}"), 1);
    assert_eq!(grapheme_count("u\u{031B}\u{0303}"), 1);
    assert_eq!(
        grapheme_count("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}"),
        1
    );
    assert_eq!(grapheme_count("\u{1F1FB}\u{1F1F3}"), 1);
    assert_eq!(grapheme_count("\u{1F44D}\u{1F3FD}"), 1);
    assert_eq!(grapheme_count("a\r\nb"), 3);
    assert_eq!(grapheme_count("Ặữ Đế"), 5);
}

#[test]
fn zero_and_len_are_always_valid_boundaries() {
    for text in SAMPLES {
        assert_eq!(check_grapheme_boundary(text, 0), Ok(()), "{text:?}");
        assert_eq!(
            check_grapheme_boundary(text, text.len()),
            Ok(()),
            "{text:?}"
        );
        assert_eq!(is_grapheme_boundary(text, 0), Ok(true));
        assert_eq!(is_grapheme_boundary(text, text.len()), Ok(true));
    }
}

#[test]
fn error_classes_are_distinct_and_exact() {
    let text = "a\u{1EC7}b"; // 'ệ' (U+1EC7) là 3 byte: 1..4
    assert_eq!(
        check_char_boundary(text, 2),
        Err(TextIndexError::NotCharBoundary)
    );
    assert_eq!(
        check_char_boundary(text, 3),
        Err(TextIndexError::NotCharBoundary)
    );
    assert_eq!(check_char_boundary(text, 4), Ok(()));
    assert_eq!(
        check_char_boundary(text, text.len() + 1),
        Err(TextIndexError::OutOfRange)
    );
    assert_eq!(
        check_grapheme_boundary(text, 2),
        Err(TextIndexError::NotCharBoundary)
    );
    assert_eq!(
        check_grapheme_boundary(text, usize::MAX),
        Err(TextIndexError::OutOfRange)
    );

    // NFD "e" + U+0323 + U+0302: giữa chữ gốc và dấu là ranh giới ký tự nhưng KHÔNG phải grapheme.
    let nfd = "e\u{0323}\u{0302}";
    assert_eq!(
        check_grapheme_boundary(nfd, 1),
        Err(TextIndexError::NotGraphemeBoundary)
    );
    assert_eq!(
        check_grapheme_boundary(nfd, 3),
        Err(TextIndexError::NotGraphemeBoundary)
    );
    assert_eq!(is_grapheme_boundary(nfd, 1), Ok(false));
    assert_eq!(
        is_grapheme_boundary(nfd, nfd.len() + 1),
        Err(TextIndexError::OutOfRange)
    );
    assert_eq!(
        next_grapheme(nfd, 1),
        Err(TextIndexError::NotGraphemeBoundary)
    );
    assert_eq!(
        prev_grapheme(nfd, 1),
        Err(TextIndexError::NotGraphemeBoundary)
    );

    // Emoji ZWJ: không có ranh giới ở giữa.
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    for i in 1..family.len() {
        assert!(check_grapheme_boundary(family, i).is_err(), "{i}");
    }
    assert_eq!(boundaries(family), vec![0, family.len()]);
}

#[test]
fn next_and_prev_walk_the_same_boundaries_in_both_directions() {
    for text in SAMPLES {
        let forward = boundaries(text);
        assert_eq!(forward.len(), grapheme_count(text) + 1, "{text:?}");
        let mut backward = vec![text.len()];
        let mut at = text.len();
        while let Some(prev) = prev_grapheme(text, at).unwrap() {
            backward.push(prev);
            at = prev;
        }
        backward.reverse();
        assert_eq!(forward, backward, "{text:?}");
        assert_eq!(next_grapheme(text, text.len()), Ok(None));
        assert_eq!(prev_grapheme(text, 0), Ok(None));
    }
}

#[test]
fn every_index_never_panics_and_classifies_consistently() {
    for text in SAMPLES {
        let graphemes = boundaries(text);
        for index in 0..=text.len() + 3 {
            let char_ok = index <= text.len() && text.is_char_boundary(index);
            let grapheme_ok = graphemes.contains(&index);
            let expected = if index > text.len() {
                Err(TextIndexError::OutOfRange)
            } else if !char_ok {
                Err(TextIndexError::NotCharBoundary)
            } else if !grapheme_ok {
                Err(TextIndexError::NotGraphemeBoundary)
            } else {
                Ok(())
            };
            assert_eq!(
                check_grapheme_boundary(text, index),
                expected,
                "{text:?} @{index}"
            );
            // Các hàm khác trả Ok/Err nhất quán, không panic.
            let _ = byte_to_char(text, index);
            let _ = byte_to_grapheme(text, index);
            let _ = byte_to_utf16(text, index);
            let _ = utf16_to_byte(text, index);
            let _ = char_to_byte(text, index);
            let _ = grapheme_to_byte(text, index);
            for dir in [Direction::Forward, Direction::Backward] {
                assert_eq!(word_boundary(text, index, dir).is_ok(), expected.is_ok());
            }
            assert_eq!(next_grapheme(text, index).is_ok(), expected.is_ok());
            assert_eq!(prev_grapheme(text, index).is_ok(), expected.is_ok());
        }
    }
}

#[test]
fn byte_char_grapheme_and_utf16_round_trip() {
    for text in SAMPLES {
        for (char_index, (byte, _)) in text.char_indices().enumerate() {
            assert_eq!(byte_to_char(text, byte), Ok(char_index), "{text:?}");
            assert_eq!(char_to_byte(text, char_index), Ok(byte), "{text:?}");
        }
        let chars = text.chars().count();
        assert_eq!(byte_to_char(text, text.len()), Ok(chars));
        assert_eq!(char_to_byte(text, chars), Ok(text.len()));
        assert_eq!(
            char_to_byte(text, chars + 1),
            Err(TextIndexError::OutOfRange)
        );

        for (g, byte) in boundaries(text).into_iter().enumerate() {
            assert_eq!(byte_to_grapheme(text, byte), Ok(g), "{text:?}");
            assert_eq!(grapheme_to_byte(text, g), Ok(byte), "{text:?}");
        }
        assert_eq!(
            grapheme_to_byte(text, grapheme_count(text) + 1),
            Err(TextIndexError::OutOfRange)
        );

        let utf16_len: usize = text.chars().map(char::len_utf16).sum();
        for (byte, _) in text.char_indices() {
            let units = byte_to_utf16(text, byte).unwrap();
            assert_eq!(utf16_to_byte(text, units), Ok(byte), "{text:?}");
        }
        assert_eq!(byte_to_utf16(text, text.len()), Ok(utf16_len));
        assert_eq!(utf16_to_byte(text, utf16_len), Ok(text.len()));
        assert_eq!(
            utf16_to_byte(text, utf16_len + 1),
            Err(TextIndexError::OutOfRange)
        );
    }
}

#[test]
fn utf16_inside_a_surrogate_pair_is_not_a_char_boundary() {
    let text = "a\u{1F600}b"; // U+1F600 là 2 đơn vị UTF-16
    assert_eq!(byte_to_utf16(text, 1), Ok(1));
    assert_eq!(byte_to_utf16(text, 5), Ok(3));
    assert_eq!(utf16_to_byte(text, 1), Ok(1));
    assert_eq!(utf16_to_byte(text, 2), Err(TextIndexError::NotCharBoundary));
    assert_eq!(utf16_to_byte(text, 3), Ok(5));
}

#[test]
fn word_boundaries() {
    let text = "hello world";
    assert_eq!(word_boundary(text, 0, Direction::Forward), Ok(5));
    assert_eq!(word_boundary(text, 5, Direction::Forward), Ok(6));
    assert_eq!(word_boundary(text, 6, Direction::Forward), Ok(11));
    assert_eq!(word_boundary(text, 11, Direction::Forward), Ok(11));
    assert_eq!(word_boundary(text, 11, Direction::Backward), Ok(6));
    assert_eq!(word_boundary(text, 6, Direction::Backward), Ok(5));
    assert_eq!(word_boundary(text, 5, Direction::Backward), Ok(0));
    assert_eq!(word_boundary(text, 0, Direction::Backward), Ok(0));
    // Giữa từ.
    assert_eq!(word_boundary(text, 2, Direction::Forward), Ok(5));
    assert_eq!(word_boundary(text, 2, Direction::Backward), Ok(0));
    // Từ tiếng Việt NFD: dấu tổ hợp không tạo ranh giới từ.
    let nfd = "Vie\u{0323}\u{0302}t Nam";
    let first_end = "Vie\u{0323}\u{0302}t".len();
    assert_eq!(word_boundary(nfd, 0, Direction::Forward), Ok(first_end));
    assert_eq!(word_boundary("", 0, Direction::Forward), Ok(0));
    assert_eq!(
        word_boundary(text, 100, Direction::Forward),
        Err(TextIndexError::OutOfRange)
    );
}

#[test]
fn empty_string() {
    assert_eq!(check_grapheme_boundary("", 0), Ok(()));
    assert_eq!(
        check_grapheme_boundary("", 1),
        Err(TextIndexError::OutOfRange)
    );
    assert_eq!(next_grapheme("", 0), Ok(None));
    assert_eq!(prev_grapheme("", 0), Ok(None));
    assert_eq!(grapheme_count(""), 0);
    assert_eq!(byte_to_utf16("", 0), Ok(0));
    assert_eq!(utf16_to_byte("", 0), Ok(0));
    assert_eq!(utf16_to_byte("", 1), Err(TextIndexError::OutOfRange));
}
