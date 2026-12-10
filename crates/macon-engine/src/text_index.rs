//! Chỉ số trong chuỗi: UTF-8 byte offset là chỉ số chuẩn (chuỗi do UI giữ); các hàm ở đây kiểm ranh
//! giới ký tự/grapheme (UAX #29) và đổi qua lại giữa byte, char, grapheme và UTF-16.
//!
//! Chỉ số không hợp lệ là LỖI ([`TextIndexError`]), không bị kẹp âm thầm và không panic. Kiểu của
//! `unicode-segmentation` không lộ ra ngoài.

use std::fmt;

use unicode_segmentation::UnicodeSegmentation;

/// Chỉ số không hợp lệ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextIndexError {
    /// Lớn hơn độ dài chuỗi (theo đơn vị của chỉ số).
    OutOfRange,
    /// Nằm giữa một ký tự nhiều byte (hoặc giữa một cặp surrogate UTF-16).
    NotCharBoundary,
    /// Nằm giữa một cụm grapheme (vd. giữa chữ gốc và dấu tổ hợp, hoặc trong chuỗi emoji ZWJ).
    NotGraphemeBoundary,
    /// Điểm có toạ độ không hữu hạn (NaN, vô cực) dùng để hit test.
    NonFinitePoint,
}

impl fmt::Display for TextIndexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::OutOfRange => "index out of range",
            Self::NotCharBoundary => "index is not on a char boundary",
            Self::NotGraphemeBoundary => "index is not on a grapheme boundary",
            Self::NonFinitePoint => "point is not finite",
        })
    }
}

impl std::error::Error for TextIndexError {}

/// Hướng tìm ranh giới từ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Về phía cuối chuỗi.
    Forward,
    /// Về phía đầu chuỗi.
    Backward,
}

/// Kiểm `index` (byte) là ranh giới ký tự UTF-8 trong `text`.
pub fn check_char_boundary(text: &str, index: usize) -> Result<(), TextIndexError> {
    if index > text.len() {
        return Err(TextIndexError::OutOfRange);
    }
    if !text.is_char_boundary(index) {
        return Err(TextIndexError::NotCharBoundary);
    }
    Ok(())
}

/// Kiểm `index` (byte) là ranh giới grapheme. `0` và `text.len()` luôn hợp lệ.
pub fn check_grapheme_boundary(text: &str, index: usize) -> Result<(), TextIndexError> {
    check_char_boundary(text, index)?;
    if index == 0 || index == text.len() {
        return Ok(());
    }
    if text.grapheme_indices(true).any(|(start, _)| start == index) {
        Ok(())
    } else {
        Err(TextIndexError::NotGraphemeBoundary)
    }
}

/// `true` nếu `index` là ranh giới grapheme; lỗi nếu `index` không phải ranh giới ký tự hoặc ngoài
/// chuỗi.
pub fn is_grapheme_boundary(text: &str, index: usize) -> Result<bool, TextIndexError> {
    match check_grapheme_boundary(text, index) {
        Ok(()) => Ok(true),
        Err(TextIndexError::NotGraphemeBoundary) => Ok(false),
        Err(e) => Err(e),
    }
}

/// Ranh giới grapheme kế tiếp sau `index`; `None` nếu `index == text.len()`. `index` phải là ranh
/// giới grapheme.
pub fn next_grapheme(text: &str, index: usize) -> Result<Option<usize>, TextIndexError> {
    check_grapheme_boundary(text, index)?;
    Ok(text[index..]
        .grapheme_indices(true)
        .nth(1)
        .map(|(offset, _)| index + offset)
        .or_else(|| (index < text.len()).then_some(text.len())))
}

/// Ranh giới grapheme liền trước `index`; `None` nếu `index == 0`. `index` phải là ranh giới
/// grapheme.
pub fn prev_grapheme(text: &str, index: usize) -> Result<Option<usize>, TextIndexError> {
    check_grapheme_boundary(text, index)?;
    Ok(text[..index]
        .grapheme_indices(true)
        .next_back()
        .map(|(start, _)| start))
}

/// Ranh giới từ (UAX #29) kế tiếp theo `direction`: `Forward` là ranh giới đầu tiên `> index` (hoặc
/// `text.len()`), `Backward` là ranh giới cuối cùng `< index` (hoặc `0`). `index` phải là ranh giới
/// grapheme. Chuỗi rỗng hoặc đã ở đầu/cuối thì trả chính `index`.
pub fn word_boundary(
    text: &str,
    index: usize,
    direction: Direction,
) -> Result<usize, TextIndexError> {
    check_grapheme_boundary(text, index)?;
    Ok(match direction {
        Direction::Forward => text
            .split_word_bound_indices()
            .map(|(start, _)| start)
            .find(|&start| start > index)
            .unwrap_or(text.len()),
        Direction::Backward => text
            .split_word_bound_indices()
            .map(|(start, _)| start)
            .take_while(|&start| start < index)
            .last()
            .unwrap_or(0),
    })
}

/// Số grapheme của `text`.
pub fn grapheme_count(text: &str) -> usize {
    text.graphemes(true).count()
}

/// Byte → chỉ số char. `byte` phải là ranh giới ký tự.
pub fn byte_to_char(text: &str, byte: usize) -> Result<usize, TextIndexError> {
    check_char_boundary(text, byte)?;
    Ok(text[..byte].chars().count())
}

/// Chỉ số char → byte. `char_index` có thể bằng số ký tự (cuối chuỗi).
pub fn char_to_byte(text: &str, char_index: usize) -> Result<usize, TextIndexError> {
    if char_index == 0 {
        return Ok(0);
    }
    text.char_indices()
        .map(|(i, _)| i)
        .chain(std::iter::once(text.len()))
        .nth(char_index)
        .ok_or(TextIndexError::OutOfRange)
}

/// Byte → chỉ số grapheme. `byte` phải là ranh giới grapheme.
pub fn byte_to_grapheme(text: &str, byte: usize) -> Result<usize, TextIndexError> {
    check_grapheme_boundary(text, byte)?;
    Ok(text[..byte].graphemes(true).count())
}

/// Chỉ số grapheme → byte. `grapheme_index` có thể bằng số grapheme (cuối chuỗi).
pub fn grapheme_to_byte(text: &str, grapheme_index: usize) -> Result<usize, TextIndexError> {
    if grapheme_index == 0 {
        return Ok(0);
    }
    text.grapheme_indices(true)
        .map(|(i, _)| i)
        .chain(std::iter::once(text.len()))
        .nth(grapheme_index)
        .ok_or(TextIndexError::OutOfRange)
}

/// Byte → chỉ số đơn vị UTF-16 (cho phía nền tảng/IME). `byte` phải là ranh giới ký tự.
pub fn byte_to_utf16(text: &str, byte: usize) -> Result<usize, TextIndexError> {
    check_char_boundary(text, byte)?;
    Ok(text[..byte].chars().map(char::len_utf16).sum())
}

/// Chỉ số UTF-16 → byte. Nằm giữa một cặp surrogate là `NotCharBoundary`; quá độ dài là `OutOfRange`.
pub fn utf16_to_byte(text: &str, utf16: usize) -> Result<usize, TextIndexError> {
    let mut units = 0;
    for (byte, ch) in text.char_indices() {
        if units == utf16 {
            return Ok(byte);
        }
        units += ch.len_utf16();
        if units > utf16 {
            return Err(TextIndexError::NotCharBoundary);
        }
    }
    if units == utf16 {
        Ok(text.len())
    } else {
        Err(TextIndexError::OutOfRange)
    }
}

/// Mọi ranh giới grapheme của `text` (gồm 0 và `text.len()`), theo thứ tự tăng. Dùng cho test.
#[cfg(test)]
pub(crate) fn grapheme_to_byte_all(text: &str) -> Vec<usize> {
    text.grapheme_indices(true)
        .map(|(i, _)| i)
        .chain(std::iter::once(text.len()))
        .collect()
}
