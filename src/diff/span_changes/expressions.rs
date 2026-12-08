//! An expression grown from a changed span.
//!
//! The span grows through the characters the dialect allows in an expression.
//! Each side stops when it is a name or a call. A character that still belongs
//! to the name at either end stays on that side.

use super::{widen, Acceptor, Edge, Span, WidenContext};
use crate::dialect::{Dialect, IdentifierCharacters};

/// Both sides of one expression, grown until each is a name or a call.
///
/// The seed passes when every character is one the dialect allows in an
/// expression. Growth stops at a finished name or call, unless the character
/// still belongs to the name at that edge. `None` means the seed does not
/// pass.
#[cfg_attr(not(test), allow(dead_code))]
fn widen_expression<'a>(span: &Span<'a>, dialect: &Dialect) -> Option<Span<'a>> {
    widen(span, expression_acceptor(dialect))
}

/// The character rule for one expression.
///
/// A character already in the seed passes when the dialect allows it in an
/// expression. A character outside the seed extends the span the same way,
/// and stops at a finished name or call unless it still belongs to the name
/// at that edge.
fn expression_acceptor<'a>(dialect: &'a Dialect) -> impl Acceptor + 'a {
    move |character, context| {
        if !dialect.expression_characters.contains(character) {
            return false;
        }
        if in_the_seed(character, context) {
            return true;
        }
        let names = &dialect.identifier_characters;
        if !name_or_call(&context.line[context.span.clone()], names) {
            return true;
        }
        match context.edge {
            Edge::Start => {
                extends_opening_name(context.line, context.span.clone(), character, names)
            }
            Edge::End => {
                extends_trailing_name(context.line, context.span.clone(), character, names)
            }
        }
    }
}

/// Whether `character` already lies inside the seed.
///
/// The walk checks those characters before it grows. A character outside the
/// seed is a growth step.
fn in_the_seed(character: char, context: &WidenContext) -> bool {
    let start = match context.edge {
        Edge::Start => match context.span.start.checked_sub(character.len_utf8()) {
            Some(start) => start,
            None => return false,
        },
        Edge::End => context.span.end,
    };
    start >= context.seed.start && start < context.seed.end
}

/// Whether `text` is a name or a call on a name.
///
/// A call is that name, then `.` and a name, or parentheses. The parentheses
/// hold nothing, digits, or another name or call. The names are the dialect's
/// identifier characters, and `.` `(` `)` are expression characters.
fn name_or_call(text: &str, names: &IdentifierCharacters) -> bool {
    let mut rest = text;
    if !take_name(&mut rest, names) {
        return false;
    }
    while !rest.is_empty() {
        match rest.chars().next() {
            Some('.') => {
                rest = &rest['.'.len_utf8()..];
                if !take_name(&mut rest, names) {
                    return false;
                }
            }
            Some('(') => {
                let Some((inside, after)) = parenthesized(rest) else {
                    return false;
                };
                if !inside.is_empty() && !name_or_call(inside, names) && !digits(inside, names) {
                    return false;
                }
                rest = after;
            }
            _ => return false,
        }
    }
    true
}

/// The name at the start of `rest`, removed from `rest`.
fn take_name(rest: &mut &str, names: &IdentifierCharacters) -> bool {
    let mut characters = rest.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    if !names.starts(first) {
        return false;
    }
    let mut length = first.len_utf8();
    for character in characters {
        if !names.continues(character) {
            break;
        }
        length += character.len_utf8();
    }
    *rest = &rest[length..];
    true
}

/// The inside of the parentheses `text` opens, and the text after them.
fn parenthesized(text: &str) -> Option<(&str, &str)> {
    let mut depth = 0;
    for (index, character) in text.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&text[1..index], &text[index + character.len_utf8()..]));
                }
            }
            _ => {}
        }
    }
    None
}

/// Whether `text` is a run of digits.
///
/// A digit continues a name and cannot open one, so this is the continue
/// characters that are not a name on their own.
fn digits(text: &str, names: &IdentifierCharacters) -> bool {
    let mut saw = false;
    for character in text.chars() {
        if !names.continues(character) || names.starts(character) {
            return false;
        }
        saw = true;
    }
    saw
}

/// Whether `character` still belongs to the name at the end of `range`.
fn extends_trailing_name(
    line: &str,
    range: std::ops::Range<usize>,
    character: char,
    names: &IdentifierCharacters,
) -> bool {
    if !names.continues(character) {
        return false;
    }
    let Some(last) = line[range].chars().next_back() else {
        return false;
    };
    names.continues(last)
}

/// Whether `character` still belongs to the name that opens `range`.
///
/// A digit continues that name only while an opening character remains
/// further left.
fn extends_opening_name(
    line: &str,
    range: std::ops::Range<usize>,
    character: char,
    names: &IdentifierCharacters,
) -> bool {
    if !names.continues(character) {
        return false;
    }
    let Some(first) = line[range.clone()].chars().next() else {
        return false;
    };
    if !names.continues(first) {
        return false;
    }
    if names.starts(character) {
        return true;
    }
    let before = range.start - character.len_utf8();
    line[..before]
        .chars()
        .rev()
        .take_while(|earlier| names.continues(*earlier))
        .any(|earlier| names.starts(earlier))
}

#[cfg(test)]
mod tests {
    use super::super::find_changed_spans;
    use super::widen_expression;
    use crate::dialect::{Dialect, ANSI_C, PYTHON, RUST};

    /// The widened text of every changed span, and where each side starts.
    fn expression_widen<'a>(
        original_line: &'a str,
        updated_line: &'a str,
        dialect: &Dialect,
    ) -> Vec<(&'a str, &'a str, usize, usize)> {
        find_changed_spans(original_line, updated_line)
            .iter()
            .map(|span| {
                let widened = widen_expression(span, dialect).expect(original_line);
                assert_eq!(widened.original_line, original_line);
                assert_eq!(widened.updated_line, updated_line);
                (
                    widened.original_text.expect("original"),
                    widened.updated_text.expect("updated"),
                    widened.original_start,
                    widened.updated_start,
                )
            })
            .collect()
    }

    #[test]
    fn widen_grows_an_expression_through_the_dialect_characters() {
        let cases = [
            (
                &RUST,
                "return item;",
                "return item.trim();",
                "item",
                "item.trim()",
            ),
            (
                &RUST,
                "return item.trim();",
                "return item;",
                "item.trim()",
                "item",
            ),
            (&RUST, "return i;", "return i.f();", "i", "i.f()"),
            (
                &RUST,
                "return something;",
                "return something.length();",
                "something",
                "something.length()",
            ),
            (
                &RUST,
                "return item2;",
                "return item2.trim();",
                "item2",
                "item2.trim()",
            ),
            (
                &RUST,
                "return item_name;",
                "return item_name.trim();",
                "item_name",
                "item_name.trim()",
            ),
            (
                &RUST,
                "    return item;",
                "    return item.trim();",
                "item",
                "item.trim()",
            ),
            (
                &RUST,
                "return item + 1;",
                "return item.trim() + 1;",
                "item",
                "item.trim()",
            ),
            (
                &RUST,
                "return item;",
                "return item.trim().len();",
                "item",
                "item.trim().len()",
            ),
            (
                &RUST,
                "return item;",
                "return item.get(1);",
                "item",
                "item.get(1)",
            ),
            (
                &RUST,
                "return None;",
                "return Ok(None);",
                "None",
                "Ok(None)",
            ),
            (
                &PYTHON,
                "value = item",
                "value = item.strip()",
                "item",
                "item.strip()",
            ),
            (
                &ANSI_C,
                "value = item;",
                "value = item.f();",
                "item",
                "item.f()",
            ),
            (
                &RUST,
                "notify(item)",
                "notify(item.trim())",
                "item",
                "item.trim()",
            ),
            (
                &RUST,
                "return item.f();",
                "return item.longer();",
                "f",
                "longer",
            ),
        ];
        for (dialect, original_line, updated_line, original_text, updated_text) in cases {
            let widened = expression_widen(original_line, updated_line, dialect);
            assert!(!widened.is_empty(), "{original_line}");
            for (original, updated, original_start, updated_start) in widened {
                assert_eq!(original, original_text, "{original_line}");
                assert_eq!(updated, updated_text, "{original_line}");
                assert_eq!(original_start, original_line.find(original_text).unwrap());
                assert_eq!(updated_start, updated_line.find(updated_text).unwrap());
            }
        }
    }
}
