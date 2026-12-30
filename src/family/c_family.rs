//! How a brace-delimited language opens, closes, and indents a named block.
//!
//! C, C++, Rust, Java, JavaScript, and Go share this reader. A dialect supplies
//! the comment mark, the identifier characters, the keywords that open a
//! named block, and whether a keywordless function needs a type before its name.
//! Braces mark a block, so a change of indentation is formatting.

use super::NamedBlock;
use crate::dialect::{BlockCategory, BlockComment, BlockEdge, Dialect, StringDelimiter};
use crate::diff::span_changes::whitespace::{strip_ascii_blank, trim_ascii_blank_start};
use crate::diff::span_changes::{
    contains_identifier, identifier_before_paren, last_identifier, next_word,
};

/// Whether the edit is only an insignificant margin.
///
/// Braces mark the block, so indentation is formatting. Trailing spaces and
/// tabs are formatting too. The lines have to match once those are removed.
/// A carriage return stays part of the line.
pub(crate) fn margin_whitespace(original_line: &str, updated_line: &str) -> bool {
    strip_ascii_blank(original_line) == strip_ascii_blank(updated_line)
}

/// The named block in `text`, when this dialect's keywords or keywordless form say so.
///
/// The keyword form reads the first line for a listed qualifier, a keyword,
/// and the name. A dialect that sets `func_receivers` also reads
/// `func (count Count) step()` as a method. A row of [`crate::dialect::FollowedName`] reads
/// `type Step struct` as a structure. The keywordless form reads an identifier
/// immediately before `(`.
/// `enclosing` is present when the block sits in one of the dialect's method
/// scopes. The whole text then has to be that one block: the dialect's start
/// token opens it, the end token closes it, and only whitespace follows the
/// close. Comments are skipped while the tokens are counted. A comment
/// marker inside a string is ordinary text. A brace written inside a string
/// is counted. A comment, a header without its body, and a run of two blocks
/// have no block.
pub(super) fn named_block(
    dialect: &Dialect,
    text: &str,
    enclosing: Option<&super::EnclosingBlock>,
) -> Option<NamedBlock> {
    if let Some(opened) = keyword_block(dialect, text) {
        return Some(opened);
    }
    if let Some(opened) = receiver_block(dialect, text) {
        return Some(opened);
    }
    if let Some(opened) = followed_name_block(dialect, text) {
        return Some(opened);
    }
    keywordless_function(dialect, text, enclosing)
}

/// A method with a receiver, when this dialect records one.
///
/// `func (count Count) step()` is a method named `step` on `Count`. The type
/// is the last identifier inside the parentheses, so a star or a package
/// prefix is not part of the name. A `func` with no receiver is the keyword
/// form, not this one. A dialect that clears `func_receivers` has no receiver.
/// The text has to be that one block.
fn receiver_block(dialect: &Dialect, text: &str) -> Option<NamedBlock> {
    if !dialect.func_receivers {
        return None;
    }
    method_receiver(dialect, block_header(dialect, text)?)
}

/// `func (count Count) step()` in `header`, when `func` is a callable keyword.
fn method_receiver(dialect: &Dialect, header: &str) -> Option<NamedBlock> {
    let rest = trim_ascii_blank_start(header);
    let (keyword, after_keyword) = next_word(&dialect.identifier_characters, rest)?;
    if !super::keyword_is_callable(dialect, keyword) {
        return None;
    }
    let after_keyword = trim_ascii_blank_start(after_keyword);
    let inside = after_keyword.strip_prefix('(')?;
    let close = inside.find(')')?;
    let type_name = last_identifier(&dialect.identifier_characters, &inside[..close])?;
    let name = super::identifier_after(&dialect.identifier_characters, &inside[close + 1..])?;
    Some(NamedBlock {
        category: BlockCategory::Method,
        name: name.to_string(),
        enclosing: Some(type_name.to_string()),
    })
}

/// A block whose name sits between an introducer and a required word.
///
/// The row supplies the introducer, the word, and the category. `type Step
/// struct` is a structure when Go lists that row. A different word after the
/// name, such as `interface`, is not this block. The text has to be that one
/// block.
fn followed_name_block(dialect: &Dialect, text: &str) -> Option<NamedBlock> {
    if dialect.followed_names.is_empty() {
        return None;
    }
    followed_name(dialect, block_header(dialect, text)?)
}

/// The [`crate::dialect::FollowedName`] row that `header` matches.
fn followed_name(dialect: &Dialect, header: &str) -> Option<NamedBlock> {
    let rest = trim_ascii_blank_start(header);
    let (introducer, after_introducer) = next_word(&dialect.identifier_characters, rest)?;
    let name = super::identifier_after(&dialect.identifier_characters, after_introducer)?;
    let name_at = trim_ascii_blank_start(after_introducer);
    let after_name = &name_at[name.len()..];
    let word = super::identifier_after(&dialect.identifier_characters, after_name)?;
    let row = dialect
        .followed_names
        .iter()
        .find(|row| row.introducer == introducer && row.word == word)?;
    Some(NamedBlock {
        category: row.category,
        name: name.to_string(),
        enclosing: None,
    })
}

/// The header of one complete block, after listed qualifiers.
///
/// A comment line, a header without its body, and a run of two blocks have
/// no header. The opening token has to appear on the first line.
fn block_header<'a>(dialect: &Dialect, text: &'a str) -> Option<&'a str> {
    let line = text.split('\n').next().unwrap_or("");
    if !dialect.line_comment.is_empty() && line.trim_start().starts_with(dialect.line_comment) {
        return None;
    }
    if !one_block(dialect, text) || !line_contains_block_start(dialect, line) {
        return None;
    }
    Some(skip_prefixes(dialect, line))
}

/// The keyword block in `text`.
///
/// A dialect with no named-block keywords has none. The first line is read
/// for the keyword and the name, and the text has to be that one block.
fn keyword_block(dialect: &Dialect, text: &str) -> Option<NamedBlock> {
    if dialect.named_block_keywords.is_empty() {
        return None;
    }
    let line = text.split('\n').next().unwrap_or("");
    if !dialect.line_comment.is_empty() && line.trim_start().starts_with(dialect.line_comment) {
        return None;
    }
    let opened = super::block_name(dialect, line)?;
    if !one_block(dialect, text) {
        return None;
    }
    Some(NamedBlock {
        category: opened.category,
        name: opened.name.to_string(),
        enclosing: None,
    })
}

/// A keywordless function in `text`.
///
/// The name is the identifier immediately before the first `(`. A statement
/// keyword in that position is not a function. `function_type_prefix` requires a
/// type before the name, as in `int step(int n) {`, or rejects one, as in
/// JavaScript `step() {`. Inside a method scope the function is a method.
/// A dialect that clears `keywordless_functions` does not use this form.
fn keywordless_function(
    dialect: &Dialect,
    text: &str,
    enclosing: Option<&super::EnclosingBlock>,
) -> Option<NamedBlock> {
    if !dialect.keywordless_functions {
        return None;
    }
    let header = block_header(dialect, text)?;
    let (name, before) = identifier_before_paren(&dialect.identifier_characters, header)?;
    if dialect
        .statement_keywords
        .iter()
        .any(|keyword| *keyword == name)
    {
        return None;
    }
    let has_type = contains_identifier(&dialect.identifier_characters, before);
    if has_type != dialect.function_type_prefix {
        return None;
    }
    if let Some(enclosing) = enclosing {
        return Some(NamedBlock {
            category: BlockCategory::Method,
            name: name.to_string(),
            enclosing: enclosing.name.clone(),
        });
    }
    Some(NamedBlock {
        category: BlockCategory::Function,
        name: name.to_string(),
        enclosing: None,
    })
}

/// Whether `line` contains the token that opens a block.
fn line_contains_block_start(dialect: &Dialect, line: &str) -> bool {
    match dialect.block_start {
        BlockEdge::Token(start) => !start.is_empty() && line.contains(start),
        BlockEdge::Indentation => false,
    }
}

/// `line` after leading spaces and listed qualifiers have been skipped.
fn skip_prefixes<'a>(dialect: &Dialect, line: &'a str) -> &'a str {
    let mut rest = trim_ascii_blank_start(line);
    loop {
        let Some(qualifier) = super::matching_qualifier(dialect, rest) else {
            return rest;
        };
        let after = &rest[qualifier.len()..];
        let next = trim_ascii_blank_start(after);
        if next.len() == after.len() {
            return rest;
        }
        rest = next;
    }
}

/// The string delimiter `rest` opens, when it opens one.
///
/// The longest opening delimiter wins. An empty delimiter is not a string.
/// A marker inside that string is ordinary text, so `//` and `/*` do not
/// start a comment. A brace inside the string still counts.
fn opened_string<'a>(dialect: &'a Dialect, rest: &str) -> Option<&'a StringDelimiter> {
    dialect
        .string_delimiters
        .iter()
        .filter(|delimiter| {
            !delimiter.start.is_empty()
                && !delimiter.end.is_empty()
                && rest.starts_with(delimiter.start)
        })
        .max_by_key(|delimiter| delimiter.start.len())
}

/// `rest` after the escape and the character it hides, when `rest` starts with that escape.
///
/// The hidden character cannot close the string. No following character
/// leaves the escape consumed.
fn after_escape<'a>(dialect: &Dialect, rest: &'a str) -> Option<&'a str> {
    let escape = dialect.string_escape?;
    if !rest.starts_with(escape) {
        return None;
    }
    let after_escape = &rest[escape.len_utf8()..];
    let Some(character) = after_escape.chars().next() else {
        return Some("");
    };
    Some(&after_escape[character.len_utf8()..])
}

/// `rest` after a line comment, when one starts here.
///
/// The comment runs to the end of the line. The newline stays for the next
/// step, except at the end of the text.
fn after_line_comment<'a>(dialect: &Dialect, rest: &'a str) -> Option<&'a str> {
    if dialect.line_comment.is_empty() || !rest.starts_with(dialect.line_comment) {
        return None;
    }
    Some(match rest.find('\n') {
        Some(index) => &rest[index..],
        None => "",
    })
}

/// The block comment `rest` opens, when it opens one.
fn opened_block_comment(dialect: &Dialect, rest: &str) -> Option<BlockComment> {
    let comment = dialect.block_comment?;
    if comment.start.is_empty() || comment.end.is_empty() || !rest.starts_with(comment.start) {
        return None;
    }
    Some(comment)
}

/// Whether `header` opens a keywordless function.
///
/// The name is the identifier immediately before `(`. A statement keyword is
/// not a function. The dialect's type-prefix rule still applies.
fn keywordless_header(dialect: &Dialect, header: &str) -> bool {
    if !dialect.keywordless_functions {
        return false;
    }
    let header = skip_prefixes(dialect, header);
    let Some((name, before)) = identifier_before_paren(&dialect.identifier_characters, header)
    else {
        return false;
    };
    if dialect
        .statement_keywords
        .iter()
        .any(|keyword| *keyword == name)
    {
        return false;
    }
    let has_type = contains_identifier(&dialect.identifier_characters, before);
    has_type == dialect.function_type_prefix
}

/// The header text on the line that `rest` is still scanning.
///
/// `before` is the whole text. `rest` is the unread suffix. The header is the
/// current line up to `rest`.
fn line_header<'a>(before: &'a str, rest: &str) -> &'a str {
    let at = before.len() - rest.len();
    let line_start = before[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
    &before[line_start..at]
}

/// Whether `text` is one complete block bounded by the dialect's tokens.
///
/// The depth starts at zero. The start token opens the block and the end
/// token closes it. The block has to open, return to zero, and leave only
/// whitespace after that close. A dialect that allows a trailing semicolon
/// also accepts one `;` there, with whitespace on either side. A second
/// block, a second semicolon, or a close that was never opened, is not one
/// block. A line comment runs to the end of its line. A block comment runs
/// from its start to its end, and an unclosed one is not one block. A
/// comment marker inside a string is ordinary text. An unclosed string is
/// not one block.
fn one_block(dialect: &Dialect, text: &str) -> bool {
    let (BlockEdge::Token(start), BlockEdge::Token(end)) = (dialect.block_start, dialect.block_end)
    else {
        return false;
    };
    if start.is_empty() || end.is_empty() {
        return false;
    }
    let mut rest = text;
    let mut depth = 0usize;
    let mut string_end: Option<&str> = None;
    while !rest.is_empty() {
        if let Some(close) = string_end {
            if let Some(after) = after_escape(dialect, rest) {
                rest = after;
                continue;
            }
            if rest.starts_with(close) {
                rest = &rest[close.len()..];
                string_end = None;
                continue;
            }
        } else {
            if let Some(delimiter) = opened_string(dialect, rest) {
                rest = &rest[delimiter.start.len()..];
                string_end = Some(delimiter.end);
                continue;
            }
            if let Some(after) = after_line_comment(dialect, rest) {
                rest = after;
                continue;
            }
            if let Some(comment) = opened_block_comment(dialect, rest) {
                let after = &rest[comment.start.len()..];
                let Some(end_at) = after.find(comment.end) else {
                    return false;
                };
                rest = &after[end_at + comment.end.len()..];
                continue;
            }
        }
        if rest.starts_with(start) {
            depth = depth.saturating_add(1);
            rest = &rest[start.len()..];
            continue;
        }
        if rest.starts_with(end) {
            if depth == 0 {
                return false;
            }
            depth -= 1;
            rest = &rest[end.len()..];
            if depth == 0 {
                return string_end.is_none() && block_tail(dialect, rest);
            }
            continue;
        }
        let Some(character) = rest.chars().next() else {
            break;
        };
        rest = &rest[character.len_utf8()..];
    }
    false
}

fn is_block_whitespace(character: char) -> bool {
    character == ' ' || character == '\t' || character == '\n' || character == '\r'
}

/// Whether `rest` is only what may follow a block that has already closed.
///
/// Whitespace may follow. When the dialect allows a trailing semicolon, one
/// `;` may follow as well, with whitespace on either side.
fn block_tail(dialect: &Dialect, rest: &str) -> bool {
    if rest.chars().all(is_block_whitespace) {
        return true;
    }
    dialect.trailing_semicolon && rest.trim_matches(is_block_whitespace) == ";"
}

/// Whether `addition` still has an open brace.
///
/// The lines already gathered run from the header through the last line that
/// belongs to the block. A `{` that has not been closed means a following
/// line is still inside. A block that has returned to depth zero does not
/// resume, so the next block stays its own record. Comments are skipped.
/// A comment marker inside a string is ordinary text. A brace written inside
/// a string is counted. An unclosed block comment keeps the block open only
/// when a brace is already open.
pub(super) fn block_resumes(dialect: &Dialect, addition: &str) -> bool {
    brace_still_open(dialect, addition)
}

/// Whether scanning `text` finishes with a brace still open.
fn brace_still_open(dialect: &Dialect, text: &str) -> bool {
    let (BlockEdge::Token(start), BlockEdge::Token(end)) = (dialect.block_start, dialect.block_end)
    else {
        return false;
    };
    if start.is_empty() || end.is_empty() {
        return false;
    }
    let mut rest = text;
    let mut depth = 0usize;
    let mut string_end: Option<&str> = None;
    while !rest.is_empty() {
        if let Some(close) = string_end {
            if let Some(after) = after_escape(dialect, rest) {
                rest = after;
                continue;
            }
            if rest.starts_with(close) {
                rest = &rest[close.len()..];
                string_end = None;
                continue;
            }
        } else {
            if let Some(delimiter) = opened_string(dialect, rest) {
                rest = &rest[delimiter.start.len()..];
                string_end = Some(delimiter.end);
                continue;
            }
            if let Some(after) = after_line_comment(dialect, rest) {
                rest = after;
                continue;
            }
            if let Some(comment) = opened_block_comment(dialect, rest) {
                let after = &rest[comment.start.len()..];
                let Some(end_at) = after.find(comment.end) else {
                    return depth > 0;
                };
                rest = &after[end_at + comment.end.len()..];
                continue;
            }
        }
        if rest.starts_with(start) {
            depth = depth.saturating_add(1);
            rest = &rest[start.len()..];
            continue;
        }
        if rest.starts_with(end) {
            if depth == 0 {
                return false;
            }
            depth -= 1;
            rest = &rest[end.len()..];
            continue;
        }
        let Some(character) = rest.chars().next() else {
            break;
        };
        rest = &rest[character.len_utf8()..];
    }
    depth > 0
}

/// The method scope that `before` leaves open, when one is still open.
///
/// Braces are counted from the top of `before`, skipping the dialect's
/// comments. A `{` belongs to the header of the line that has not yet opened
/// its block: `impl` and `trait` open a method scope, `fn` opens a callable,
/// and a keywordless function header does too. A header that follows `{` on
/// the same line is read. The name is the identifier after that keyword, so
/// `impl Count` names `Count` and `impl Foo for Bar` names `Foo`. An `if`,
/// a `struct`, or a brace in `-> impl Bar` does not. The innermost callable
/// or method scope decides. A comment marker inside a string is ordinary
/// text. A brace written inside a string is counted.
pub(super) fn enclosing_block(dialect: &Dialect, before: &str) -> Option<super::EnclosingBlock> {
    let (BlockEdge::Token(start), BlockEdge::Token(end)) = (dialect.block_start, dialect.block_end)
    else {
        return None;
    };
    if start.is_empty() || end.is_empty() {
        return None;
    }
    let mut rest = before;
    let mut stack: Vec<Option<super::BlockRole>> = Vec::new();
    let mut in_header = true;
    let mut header_seen = false;
    let mut header_role: Option<super::BlockRole> = None;
    let mut string_end: Option<&str> = None;
    while !rest.is_empty() {
        if let Some(close) = string_end {
            if rest.starts_with('\n') || rest.starts_with('\r') {
                rest = &rest[1..];
                continue;
            }
            if let Some(after) = after_escape(dialect, rest) {
                rest = after;
                continue;
            }
            if rest.starts_with(close) {
                rest = &rest[close.len()..];
                string_end = None;
                continue;
            }
        } else {
            if rest.starts_with('\n') || rest.starts_with('\r') {
                rest = &rest[1..];
                in_header = true;
                header_seen = false;
                continue;
            }
            if rest.starts_with(' ') || rest.starts_with('\t') {
                rest = &rest[1..];
                continue;
            }
            if let Some(delimiter) = opened_string(dialect, rest) {
                rest = &rest[delimiter.start.len()..];
                string_end = Some(delimiter.end);
                continue;
            }
            if let Some(after) = after_line_comment(dialect, rest) {
                rest = after;
                continue;
            }
            if let Some(comment) = opened_block_comment(dialect, rest) {
                let after = &rest[comment.start.len()..];
                let Some(end_at) = after.find(comment.end) else {
                    break;
                };
                rest = &after[end_at + comment.end.len()..];
                continue;
            }
        }
        if rest.starts_with(start) {
            let mut role = header_role.take();
            if role.is_none() && keywordless_header(dialect, line_header(before, rest)) {
                role = Some(super::BlockRole::Callable);
            }
            stack.push(role);
            header_seen = false;
            in_header = true;
            rest = &rest[start.len()..];
            continue;
        }
        if rest.starts_with(end) {
            stack.pop();
            header_role = None;
            header_seen = false;
            in_header = true;
            rest = &rest[end.len()..];
            continue;
        }
        if string_end.is_some() {
            let Some(character) = rest.chars().next() else {
                break;
            };
            rest = &rest[character.len_utf8()..];
            continue;
        }
        if in_header && !header_seen {
            if let Some(qualifier) = super::matching_qualifier(dialect, rest) {
                rest = &rest[qualifier.len()..];
                continue;
            }
        }
        if let Some((word, after)) = next_word(&dialect.identifier_characters, rest) {
            if in_header && !header_seen {
                header_role = header_role_of(dialect, word, after);
                header_seen = true;
            }
            in_header = false;
            rest = after;
            continue;
        }
        let Some(character) = rest.chars().next() else {
            break;
        };
        if character == ';' {
            header_role = None;
            header_seen = false;
            in_header = true;
        } else {
            in_header = false;
        }
        rest = &rest[character.len_utf8()..];
    }
    enclosing_of(&stack)
}

/// The role of a header word, including the type name when it is a method scope.
fn header_role_of(dialect: &Dialect, word: &str, after: &str) -> Option<super::BlockRole> {
    if super::keyword_is_method_scope(dialect, word) {
        let name = super::identifier_after(&dialect.identifier_characters, after);
        Some(super::BlockRole::Method(name.map(str::to_string)))
    } else if super::keyword_is_callable(dialect, word) {
        Some(super::BlockRole::Callable)
    } else {
        None
    }
}

/// The innermost callable or method scope still open on `stack`.
fn enclosing_of(stack: &[Option<super::BlockRole>]) -> Option<super::EnclosingBlock> {
    for role in stack.iter().rev() {
        match role {
            None => continue,
            Some(super::BlockRole::Callable) => return None,
            Some(super::BlockRole::Method(name)) => {
                return Some(super::EnclosingBlock { name: name.clone() });
            }
        }
    }
    None
}
