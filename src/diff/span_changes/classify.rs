//! Integer changes read from the changed spans on one line.
//!
//! Each changed span widens through digits, and through a minus when that
//! minus starts the number. When every span is an integer and those widened
//! spans do not cover the same characters, the line is those integer changes.

#![cfg_attr(not(test), allow(dead_code))]

use super::{find_changed_spans, Classification, Edge, Span};

/// The integer changes for the changed spans on one line.
///
/// `None` means a span is not an integer, or two widened spans cover the same
/// characters.
pub(crate) fn classify_spans(
    path: &str,
    old_line: &str,
    new_line: &str,
) -> Option<Vec<Classification>> {
    let spans = find_changed_spans(old_line, new_line);
    let mut changes = Vec::new();
    let mut old_ranges = Vec::new();
    let mut new_ranges = Vec::new();
    for span in &spans {
        let (change, old_range, new_range) = classify_span(path, old_line, new_line, span)?;
        if covers(&old_ranges, &old_range) || covers(&new_ranges, &new_range) {
            return None;
        }
        old_ranges.push(old_range);
        new_ranges.push(new_range);
        changes.push(change);
    }
    if changes.is_empty() {
        None
    } else {
        Some(changes)
    }
}

/// The integer change for one changed span.
///
/// `None` means the span is not an integer.
fn classify_span(
    path: &str,
    old_line: &str,
    new_line: &str,
    span: &Span<'_>,
) -> Option<(
    Classification,
    std::ops::Range<usize>,
    std::ops::Range<usize>,
)> {
    as_integer(path, old_line, new_line, span)
}

/// One integer, widened through digits and a leading minus on each side.
///
/// The old side widens on the old line and the new side widens on the new
/// line. `None` means a side is empty, off its line, or already holds a
/// character an integer rejects.
fn as_integer(
    _path: &str,
    old_line: &str,
    new_line: &str,
    span: &Span<'_>,
) -> Option<(
    Classification,
    std::ops::Range<usize>,
    std::ops::Range<usize>,
)> {
    let old = widen_integer(span)?;
    let new_text = span.new_text?;
    let new_start = offset_in(new_line, new_text)?;
    let new_end = new_start + new_text.len();
    let new = widen_integer(&Span::simple(new_line, new_start..new_end))?;
    let old_value = old.original_text?;
    let new_value = new.original_text?;
    if !super::constant::is_integer(old_value) || !super::constant::is_integer(new_value) {
        return None;
    }
    let digits_at = old.start + old_value.find(|character: char| character.is_ascii_digit())?;
    let occurrence = occurrence_of_digits(old_line, digits_at)?;
    Some((
        Classification::Constant {
            old_value: old_value.to_string(),
            new_value: new_value.to_string(),
            occurrence,
        },
        old.range(),
        new.range(),
    ))
}

/// `span` grown through digits, and through a minus that starts the number.
fn widen_integer<'a>(span: &Span<'a>) -> Option<Span<'a>> {
    let line = span.line;
    super::widen(span, move |character, grown, edge| {
        integer_character(line, character, &grown, edge)
    })
}

/// Whether `character` can sit in an integer at `edge`.
fn integer_character(
    line: &str,
    character: char,
    grown: &std::ops::Range<usize>,
    edge: Edge,
) -> bool {
    match edge {
        Edge::End => character.is_ascii_digit(),
        Edge::Start => character.is_ascii_digit() || leading_minus(line, character, grown),
    }
}

/// Whether this minus starts the number that follows it.
///
/// A minus after a name, a digit, or a closing bracket is subtraction. A
/// second minus glued to the digits is an operator.
fn leading_minus(line: &str, character: char, grown: &std::ops::Range<usize>) -> bool {
    if character != '-' {
        return false;
    }
    let Some(minus_at) = grown.start.checked_sub(character.len_utf8()) else {
        return false;
    };
    if line
        .get(grown.start..grown.end)
        .is_some_and(|text| text.contains('-'))
    {
        return false;
    }
    if minus_at > 0
        && line.as_bytes()[minus_at - 1] == b'-'
        && line[minus_at + character.len_utf8()..grown.end]
            .chars()
            .all(|item| item.is_ascii_digit())
    {
        return false;
    }
    match line[..minus_at].chars().next_back() {
        None => true,
        Some(before) => {
            !before.is_ascii_alphanumeric()
                && before != '_'
                && !matches!(before, ')' | ']' | '}' | '\'' | '"' | '`')
        }
    }
}

/// Whether `range` covers a character already listed in `ranges`.
fn covers(ranges: &[std::ops::Range<usize>], range: &std::ops::Range<usize>) -> bool {
    ranges
        .iter()
        .any(|found| found.start < range.end && range.start < found.end)
}

/// The byte offset of `text` inside `line`.
fn offset_in(line: &str, text: &str) -> Option<usize> {
    let start = (text.as_ptr() as usize).checked_sub(line.as_ptr() as usize)?;
    if start > line.len() || !line.is_char_boundary(start) {
        return None;
    }
    let end = start.checked_add(text.len())?;
    if line.get(start..end).is_none() {
        return None;
    }
    Some(start)
}

/// The 1-based index of the digit run that starts at `digits_at`.
fn occurrence_of_digits(line: &str, digits_at: usize) -> Option<usize> {
    let mut count = 0;
    let mut index = 0;
    let mut found = None;
    while index < line.len() {
        let character = line[index..].chars().next()?;
        if character.is_ascii_digit() {
            count += 1;
            if index == digits_at {
                found = Some(count);
            }
            index += character.len_utf8();
            while index < line.len() {
                let next = line[index..].chars().next()?;
                if !next.is_ascii_digit() {
                    break;
                }
                index += next.len_utf8();
            }
            continue;
        }
        index += character.len_utf8();
    }
    found
}

#[cfg(test)]
mod tests {
    use super::classify_spans;
    use super::Classification;

    fn integer_changes(old_line: &str, new_line: &str) -> Option<Vec<(String, String, usize)>> {
        let changes = classify_spans("src/main.rs", old_line, new_line)?;
        let mut values = Vec::new();
        for change in changes {
            let Classification::Constant {
                old_value,
                new_value,
                occurrence,
            } = change
            else {
                return None;
            };
            values.push((old_value, new_value, occurrence));
        }
        Some(values)
    }

    #[test]
    fn digits_widen_to_an_integer() {
        assert_eq!(
            integer_changes("let n = 12;", "let n = 13;"),
            Some(vec![("12".to_string(), "13".to_string(), 1)])
        );
        assert_eq!(
            integer_changes("let n = 9;", "let n = 10;"),
            Some(vec![("9".to_string(), "10".to_string(), 1)])
        );
        assert_eq!(
            integer_changes("let n = 10;", "let n = 9;"),
            Some(vec![("10".to_string(), "9".to_string(), 1)])
        );
        assert_eq!(
            integer_changes("let n = -9;", "let n = -10;"),
            Some(vec![("-9".to_string(), "-10".to_string(), 1)])
        );
        assert_eq!(
            integer_changes("let n = -12;", "let n = -3;"),
            Some(vec![("-12".to_string(), "-3".to_string(), 1)])
        );
        assert_eq!(
            integer_changes("let n = a-12;", "let n = a-13;"),
            Some(vec![("12".to_string(), "13".to_string(), 1)])
        );
        assert_eq!(
            integer_changes("let n = --12;", "let n = --13;"),
            Some(vec![("12".to_string(), "13".to_string(), 1)])
        );
        assert_eq!(
            integer_changes("let n: u32 = 9;", "let n: u32 = 10;"),
            Some(vec![("9".to_string(), "10".to_string(), 2)])
        );
        assert_eq!(
            integer_changes("let a = 1; let b = 12;", "let a = 1; let b = 13;"),
            Some(vec![("12".to_string(), "13".to_string(), 2)])
        );
    }

    #[test]
    fn a_span_that_is_not_an_integer_returns_nothing() {
        assert_eq!(integer_changes("let n = foo;", "let n = bar;"), None);
        assert_eq!(integer_changes("let n = 1;", "let n =  1;"), None);
        assert_eq!(
            integer_changes("let p = foo/bar;", "let p = foo/baz;"),
            None
        );
        assert_eq!(integer_changes("let n = 1 + x;", "let n = 2 + y;"), None);
        assert_eq!(integer_changes("let n = 101;", "let n = 202;"), None);
        assert_eq!(integer_changes("let n = 12;", "let n = 12;"), None);
    }
}
