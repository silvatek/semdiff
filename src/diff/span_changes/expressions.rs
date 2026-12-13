//! An expression grown from a changed span.
//!
//! The span grows through the characters the dialect allows in an expression.
//! Each side stops when it is a name or a call. A character that still belongs
//! to the name at either end stays on that side. An operator in the seed joins
//! the expression beside it. The blanks between that operator and the
//! expression stay in the span, including a blank already in the seed. A quoted
//! string stays in the expression, quotes included, and so does every character
//! between those quotes. `:` is one of
//! the characters the dialect allows.

use super::{Acceptor, Edge, WidenContext};
use crate::dialect::{Dialect, IdentifierCharacters, StringDelimiter};

/// The character rule for one expression.
///
/// A character already in the seed passes when the dialect allows it in an
/// expression, or when it is a blank beside the one operator in the seed. A
/// character outside the seed extends the span the same way, and stops at a
/// finished name or call unless it still belongs to the name at that edge.
/// When the seed holds one operator, the character is judged on the
/// expression beside that operator. A character in a quoted string belongs
/// to the expression, quotes included.
pub(in crate::diff::span_changes) fn expression_acceptor<'a>(
    dialect: &'a Dialect,
) -> impl Acceptor + 'a {
    move |character, context| {
        if in_quoted_string(character, context, dialect) {
            return true;
        }
        if in_the_seed(character, context) {
            return dialect.expression_characters.contains(character)
                || blank_beside_operator(character, context, dialect);
        }
        if let Some(operator) = operator_in_seed(context, dialect) {
            return beside_operator(character, context, operator, dialect);
        }
        extends_expression(character, context, dialect)
    }
}

/// Whether `character` extends an expression that is not joined by an operator.
fn extends_expression(character: char, context: &WidenContext, dialect: &Dialect) -> bool {
    if !dialect.expression_characters.contains(character) {
        return false;
    }
    let names = &dialect.identifier_characters;
    if !name_or_call(&context.line[context.span.clone()], names) {
        return true;
    }
    match context.edge {
        Edge::Start => extends_opening_name(context.line, context.span.clone(), character, names),
        Edge::End => extends_trailing_name(context.line, context.span.clone(), character, names),
    }
}

/// The one operator in the seed.
///
/// That operator joins the expression on each side of it. A seed with no
/// operator, or with two, is `None`.
fn operator_in_seed(context: &WidenContext, dialect: &Dialect) -> Option<std::ops::Range<usize>> {
    let mut found = None;
    let mut offset = context.seed.start;
    for character in context.line[context.seed.clone()].chars() {
        let end = offset + character.len_utf8();
        if dialect.is_operator(character) {
            if found.is_some() {
                return None;
            }
            found = Some(offset..end);
        }
        offset = end;
    }
    found
}

/// Whether `character` is a blank in the seed beside its one operator.
///
/// Those blanks belong to the expression. A seed with no operator, or with
/// two, has no such blank.
fn blank_beside_operator(character: char, context: &WidenContext, dialect: &Dialect) -> bool {
    if !super::whitespace::is_ascii_blank(character) {
        return false;
    }
    let Some(operator) = operator_in_seed(context, dialect) else {
        return false;
    };
    let Some(at) = character_index(character, context) else {
        return false;
    };
    let between = if at < operator.start {
        at + character.len_utf8()..operator.start
    } else if at >= operator.end {
        operator.end..at
    } else {
        return false;
    };
    super::whitespace::only_ascii_blank(&context.line[between])
}

/// Whether `character` belongs to the expression beside `operator`.
///
/// A blank stays in the join while that side is still blank. The side then
/// grows through the expression characters and stops when it is a name or a
/// call, unless the character still belongs to the name at that edge.
fn beside_operator(
    character: char,
    context: &WidenContext,
    operator: std::ops::Range<usize>,
    dialect: &Dialect,
) -> bool {
    let side = side_of_operator(context, &operator);
    let text = &context.line[side.clone()];
    if super::whitespace::is_ascii_blank(character) {
        return super::whitespace::only_ascii_blank(text);
    }
    if !dialect.expression_characters.contains(character) {
        return false;
    }
    let names = &dialect.identifier_characters;
    let expression = expression_beside(context.line, side, context.edge);
    if !name_or_call(&context.line[expression.clone()], names) {
        return true;
    }
    match context.edge {
        Edge::Start => extends_opening_name(context.line, expression, character, names),
        Edge::End => extends_trailing_name(context.line, expression, character, names),
    }
}

/// The text on this edge of `operator`, inside the span already accepted.
fn side_of_operator(
    context: &WidenContext,
    operator: &std::ops::Range<usize>,
) -> std::ops::Range<usize> {
    match context.edge {
        Edge::Start => context.span.start..operator.start,
        Edge::End => operator.end..context.span.end,
    }
}

/// `side` without the blanks that sit against the operator.
fn expression_beside(
    line: &str,
    side: std::ops::Range<usize>,
    edge: Edge,
) -> std::ops::Range<usize> {
    let text = &line[side.clone()];
    match edge {
        Edge::End => {
            let trimmed = super::whitespace::trim_ascii_blank_start(text);
            let start = side.start + (text.len() - trimmed.len());
            start..side.end
        }
        Edge::Start => {
            let trimmed = text.trim_end_matches(super::whitespace::is_ascii_blank);
            side.start..side.start + trimmed.len()
        }
    }
}

/// Whether `character` already lies inside the seed.
///
/// The walk checks those characters before it grows. A character outside the
/// seed is a growth step.
fn in_the_seed(character: char, context: &WidenContext) -> bool {
    let Some(start) = character_index(character, context) else {
        return false;
    };
    start >= context.seed.start && start < context.seed.end
}

/// The byte index of `character` on the edge being read.
fn character_index(character: char, context: &WidenContext) -> Option<usize> {
    match context.edge {
        Edge::Start => context.span.start.checked_sub(character.len_utf8()),
        Edge::End => Some(context.span.end),
    }
}

/// Whether `character` belongs to a quoted string, the quotes included.
///
/// The quotes and every character between them are part of the expression.
/// A character the dialect does not otherwise allow still belongs while it
/// sits in that string.
fn in_quoted_string(character: char, context: &WidenContext, dialect: &Dialect) -> bool {
    let Some(at) = character_index(character, context) else {
        return false;
    };
    super::line_regions(dialect, context.line)
        .strings
        .into_iter()
        .any(|(content_from, content_to)| {
            string_covers(dialect, context.line, content_from, content_to, at)
        })
}

/// Whether `at` lies in the string whose content is `content_from..content_to`.
///
/// The range includes the opening quote and the closing quote.
fn string_covers(
    dialect: &Dialect,
    line: &str,
    content_from: usize,
    content_to: usize,
    at: usize,
) -> bool {
    let Some(delimiter) = delimiter_opened_at(dialect, line, content_from) else {
        return at >= content_from && at < content_to;
    };
    let open = content_from - delimiter.start.len();
    let close = if line[content_to..].starts_with(delimiter.end) {
        content_to + delimiter.end.len()
    } else {
        content_to
    };
    at >= open && at < close
}

/// The delimiter that opened the string content at `content_from`.
///
/// The longest delimiter that ends there is the one the line used.
fn delimiter_opened_at<'a>(
    dialect: &'a Dialect,
    line: &str,
    content_from: usize,
) -> Option<&'a StringDelimiter> {
    dialect
        .string_delimiters
        .iter()
        .filter(|delimiter| {
            !delimiter.start.is_empty()
                && content_from >= delimiter.start.len()
                && line.get(content_from - delimiter.start.len()..content_from)
                    == Some(delimiter.start)
        })
        .max_by_key(|delimiter| delimiter.start.len())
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
