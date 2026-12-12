//! Integers and boolean constants on one line.
//!
//! An integer is a maximal ASCII digit sequence. A leading `-` is part of it
//! when that minus starts the number: nothing before it produces a value, so
//! the start of the line, an operator, or a word such as `return` all
//! qualify. A minus after a value is subtraction and stays outside the
//! integer, as in `count-1` or `items[i]-1`. A `--` glued to the digits is
//! an operator. Digits inside a string or a comment, and digits that continue
//! an identifier, are not the integer. A file with no dialect is not read
//! for constants.
//!
//! A boolean constant is a value the dialect lists, as a whole name. One
//! inside a string or a comment is not that constant. ANSI C lists none.

use crate::dialect::{dialect_for_path, Dialect};

/// Replaces one integer on `line`.
///
/// `occurrence` is the 1-based index among maximal digit sequences. The text
/// of that integer, including a unary minus when the dialect counts it, has
/// to be `old_value`. A missing sequence is an error.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn replace_integer(
    path: &str,
    line: &str,
    old_value: &str,
    new_value: &str,
    occurrence: usize,
) -> Result<String, String> {
    let (start, end) = integer_range(path, line, old_value, occurrence)?;
    let mut replaced = String::new();
    replaced.push_str(&line[..start]);
    replaced.push_str(new_value);
    replaced.push_str(&line[end..]);
    Ok(replaced)
}

/// The byte range of one integer on `line`.
///
/// `occurrence` is the 1-based index among maximal digit sequences. The text
/// of that integer, including a unary minus when the dialect counts it, has
/// to be `old_value`. The range is the whole constant, including digits that
/// the old and new values share.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn integer_range(
    path: &str,
    line: &str,
    old_value: &str,
    occurrence: usize,
) -> Result<(usize, usize), String> {
    let Some(dialect) = dialect_for_path(path) else {
        return Err(format!("{path} has no dialect"));
    };
    let Some(run) = digit_runs(dialect, line)
        .get(occurrence.wrapping_sub(1))
        .copied()
    else {
        return Err(format!("integer {old_value} does not occur"));
    };
    let start = if occurrence == 0 || continues_identifier(dialect, line, run.digits) {
        run.digits
    } else {
        run.signed
    };
    if occurrence == 0 || &line[start..run.end] != old_value {
        return Err(format!("integer {old_value} does not occur"));
    }
    Ok((start, run.end))
}

/// Every integer on `line` whose text is `old_value`.
///
/// The range is the whole constant, including a unary minus when that minus
/// belongs to the number. A file with no dialect is an error.
pub(crate) fn integer_matches(
    path: &str,
    line: &str,
    old_value: &str,
) -> Result<Vec<(usize, usize)>, String> {
    let Some(dialect) = dialect_for_path(path) else {
        return Err(format!("{path} has no dialect"));
    };
    let mut found = Vec::new();
    for run in digit_runs(dialect, line) {
        let start = if continues_identifier(dialect, line, run.digits) {
            run.digits
        } else {
            run.signed
        };
        if &line[start..run.end] == old_value {
            found.push((start, run.end));
        }
    }
    Ok(found)
}

/// Whether `text` is an integer constant, optionally signed.
///
/// A sign is one leading `-`. Spaces or tabs may sit between that minus and
/// the digits, as they do in `return - 1`. The digits are a non-empty ASCII
/// sequence. `+1`, `--1`, and a trailing space are not integers.
pub(crate) fn is_integer(text: &str) -> bool {
    let digits = match text.strip_prefix('-') {
        Some(rest) => super::whitespace::trim_ascii_blank_start(rest),
        None => text,
    };
    !digits.is_empty() && digits.chars().all(|character| character.is_ascii_digit())
}

/// Replaces one boolean constant on `line`.
///
/// `occurrence` is the 1-based index among the dialect's boolean values.
/// The text of that value has to be `old_value`. A missing value is an error.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn replace_boolean(
    path: &str,
    line: &str,
    old_value: &str,
    new_value: &str,
    occurrence: usize,
) -> Result<String, String> {
    let (start, end) = boolean_range(path, line, old_value, occurrence)?;
    let mut replaced = String::new();
    replaced.push_str(&line[..start]);
    replaced.push_str(new_value);
    replaced.push_str(&line[end..]);
    Ok(replaced)
}

/// The byte range of one boolean value on `line`.
///
/// `occurrence` is the 1-based index among the dialect's boolean values.
/// The text of that value has to be `old_value`. The range is the whole
/// value, including letters that the old and new values share.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn boolean_range(
    path: &str,
    line: &str,
    old_value: &str,
    occurrence: usize,
) -> Result<(usize, usize), String> {
    let Some(dialect) = dialect_for_path(path) else {
        return Err(format!("{path} has no dialect"));
    };
    let Some((start, end)) = boolean_tokens(dialect, line)
        .get(occurrence.wrapping_sub(1))
        .copied()
    else {
        return Err(format!("boolean {old_value} does not occur"));
    };
    if occurrence == 0 || &line[start..end] != old_value {
        return Err(format!("boolean {old_value} does not occur"));
    }
    Ok((start, end))
}

/// Every boolean value on `line` whose text is `old_value`.
///
/// A file with no dialect is an error. A dialect that lists no booleans
/// reports none.
pub(crate) fn boolean_matches(
    path: &str,
    line: &str,
    old_value: &str,
) -> Result<Vec<(usize, usize)>, String> {
    let Some(dialect) = dialect_for_path(path) else {
        return Err(format!("{path} has no dialect"));
    };
    Ok(boolean_tokens(dialect, line)
        .into_iter()
        .filter(|(start, end)| &line[*start..*end] == old_value)
        .collect())
}

/// Whether `text` is a boolean value for the file at `path`.
///
/// The dialect lists the values. A file with no dialect, and a dialect
/// that lists none, has no boolean constants.
pub(crate) fn is_boolean(path: &str, text: &str) -> bool {
    let Some(dialect) = dialect_for_path(path) else {
        return false;
    };
    dialect
        .boolean_constants
        .iter()
        .any(|spelling| *spelling == text)
}

/// Boolean values on `line`, as byte offsets of the whole name.
///
/// A value is a whole name. `true_flag` is a name, not the boolean `true`.
/// A value inside a string is still listed, so `occurrence` stays put.
fn boolean_tokens(dialect: &Dialect, line: &str) -> Vec<(usize, usize)> {
    let characters = &dialect.identifier_characters;
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < line.len() {
        let Some(character) = line[index..].chars().next() else {
            break;
        };
        if characters.starts(character) {
            if let Some(name) = super::widen(
                &super::Span::simple(line, index..index + character.len_utf8()),
                super::name_acceptor(characters),
            ) {
                if let Some(text) = name.original_text {
                    if dialect
                        .boolean_constants
                        .iter()
                        .any(|spelling| *spelling == text)
                    {
                        tokens.push((name.original_start, name.original_start + text.len()));
                    }
                    index = name.original_start + text.len();
                    continue;
                }
            }
        }
        index += character.len_utf8();
    }
    tokens
}

/// One maximal digit sequence, including a unary minus when that minus starts it.
///
/// `digits` is the first digit. `signed` is that digit when no minus belongs
/// to the integer, and the minus when one does. A run inside a name still
/// has both.
#[derive(Clone, Copy)]
struct DigitRun {
    digits: usize,
    signed: usize,
    end: usize,
}

/// Maximal ASCII digit sequences on `line`.
///
/// Each run is one widening: digits toward the end, and a unary minus toward
/// the start. Blanks between that minus and the digits stay inside the run.
fn digit_runs(dialect: &Dialect, line: &str) -> Vec<DigitRun> {
    let mut runs = Vec::new();
    let mut index = 0;
    while index < line.len() {
        let Some(character) = line[index..].chars().next() else {
            break;
        };
        if character.is_ascii_digit() {
            let digits = index;
            let span = super::widen(
                &super::Span::simple(line, digits..digits + character.len_utf8()),
                |character, context| match context.edge {
                    super::Edge::End => character.is_ascii_digit(),
                    super::Edge::Start => {
                        character.is_ascii_digit()
                            || extends_to_sign(
                                dialect,
                                context.line,
                                digits,
                                context.span.start,
                                character,
                            )
                    }
                },
            )
            .map(|span| span.range())
            .unwrap_or(digits..digits + character.len_utf8());
            let signed = if line[span.start..digits].contains('-') {
                span.start
            } else {
                digits
            };
            runs.push(DigitRun {
                digits,
                signed,
                end: span.end,
            });
            index = span.end;
            continue;
        }
        index += character.len_utf8();
    }
    runs
}

/// Whether `character`, moving back from the digits, still belongs to the integer.
///
/// Blanks are accepted so the minus beyond them is reached in the same
/// widening. That minus is kept once, and only when it starts the number.
/// `--` glued to the digits is an operator, so the digits stand alone.
fn extends_to_sign(
    dialect: &Dialect,
    line: &str,
    digits: usize,
    span_start: usize,
    character: char,
) -> bool {
    let taken = &line[span_start..digits];
    if taken.contains('-') {
        return false;
    }
    if super::whitespace::is_ascii_blank(character) {
        return true;
    }
    if character != '-' {
        return false;
    }
    let minus_at = span_start - character.len_utf8();
    if minus_at > 0 && line.as_bytes()[minus_at - 1] == b'-' && minus_at + 1 == digits {
        return false;
    }
    minus_is_unary(dialect, line, minus_at)
}

/// Whether the `-` at `minus_at` starts a number.
///
/// A value ends at an identifier, a digit, a closing bracket, or a quote.
/// `true-1` is subtraction. A listed word such as `return` or `not` does not
/// produce a value, so `return -1` is the integer. `>` is an operator, so
/// `a > -1` includes the sign.
fn minus_is_unary(dialect: &Dialect, line: &str, minus_at: usize) -> bool {
    let characters = &dialect.identifier_characters;
    let span = super::preceding_name(characters, line, minus_at);
    let word = line[span.start..span.end].trim_end_matches(super::whitespace::is_ascii_blank);
    if let Some(first) = word.chars().next() {
        if !characters.starts(first) {
            return false;
        }
        return dialect
            .unary_minus_keywords
            .iter()
            .any(|keyword| *keyword == word);
    }
    let Some(character) = line[..span.start].chars().next_back() else {
        return true;
    };
    if matches!(character, ')' | ']' | '}' | '\'' | '"' | '`') {
        return false;
    }
    !characters.continues(character)
}

/// Whether the character before `start` continues an identifier.
///
/// A digit sequence there is the tail of a name, such as the `1` in `count1`.
fn continues_identifier(dialect: &Dialect, line: &str, start: usize) -> bool {
    let Some(before) = line[..start].chars().next_back() else {
        return false;
    };
    dialect.identifier_characters.continues(before)
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::{is_boolean, is_integer, replace_boolean, replace_integer};

    #[test]
    fn an_integer_is_digits_with_an_optional_minus() {
        assert!(is_integer("-10"));
        assert!(is_integer("- 1"));
        assert!(!is_integer("--1"));
        assert!(!is_integer("-"));
        assert!(!is_integer("+1"));
    }

    #[test]
    fn a_boolean_is_a_spelling_the_dialect_lists() {
        assert!(is_boolean("src/main.rs", "true"));
        assert!(is_boolean("calc.py", "True"));
        assert!(!is_boolean("src/main.rs", "True"));
        assert!(!is_boolean("src/main.c", "true"));
        assert!(!is_boolean("notes.txt", "true"));
    }

    #[test]
    fn replace_writes_the_one_sequence() {
        assert_eq!(
            replace_integer("src/main.rs", "let n = 1; let m = 1;", "1", "2", 2).unwrap(),
            "let n = 1; let m = 2;"
        );
        assert_eq!(
            replace_integer("src/main.rs", "let n = -1;", "-1", "-2", 1).unwrap(),
            "let n = -2;"
        );
        assert!(replace_integer("src/main.rs", "let n = a-1;", "-1", "-2", 1).is_err());
        assert!(replace_integer("src/main.rs", "let n = 1;", "1", "2", 2).is_err());
        assert!(replace_integer("src/main.rs", "let n = 1;", "9", "2", 1).is_err());
    }

    #[test]
    fn replace_writes_the_one_boolean() {
        assert_eq!(
            replace_boolean(
                "src/main.rs",
                "let a = true; let b = true;",
                "true",
                "false",
                2
            )
            .unwrap(),
            "let a = true; let b = false;"
        );
        assert_eq!(
            replace_boolean("src/main.rs", "let n = a-true;", "true", "false", 1).unwrap(),
            "let n = a-false;"
        );
        assert!(replace_boolean("src/main.rs", "let n = true;", "true", "false", 2).is_err());
        assert!(replace_boolean("src/main.rs", "let n = true;", "false", "true", 1).is_err());
        assert!(replace_boolean("src/main.c", "int n = true;", "true", "false", 1).is_err());
    }
}
