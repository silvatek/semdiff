//! Spans on one line, and how far a span can grow.
//!
//! A span is a range of text. [`widen`] grows it through the characters
//! `accept` allows. A string or a comment on the line marks a span that lies
//! inside it.

mod changed;
mod classify;

pub(crate) use classify::classify_spans;
pub(crate) mod constant;
mod expressions;
pub(crate) mod identifier;
pub(crate) mod whitespace;

#[allow(unused_imports)]
pub(crate) use changed::find_changed_spans;

use crate::dialect::{Dialect, IdentifierCharacters, StringDelimiter};
/// Whether `line[start..end]` lies inside a string.
///
/// `start` and `end` are byte offsets. The span has to be non-empty and lie
/// entirely between one pair of the dialect's string delimiters. Those
/// delimiters are not inside the string. The longest opening delimiter wins,
/// so `"""` is one string. `string_escape`, when set, makes the next character
/// ordinary text, so `\"` does not close a `"` string. A line comment, and a
/// block comment on this line, hide the quotes inside them. A string or a
/// comment that began on an earlier line is outside this function's view.
fn span_in_string(dialect: &Dialect, line: &str, start: usize, end: usize) -> bool {
    span_inside(&line_regions(dialect, line).strings, line, start, end)
}

/// Whether `line[start..end]` lies inside a comment.
///
/// `start` and `end` are byte offsets. The span has to be non-empty and lie
/// entirely inside a comment that opens on this line. The comment markers
/// themselves are outside. A `//` or `#` runs to the end of the line, and a
/// `/*` runs to `*/` or to the end of the line. A marker inside a string does
/// not open a comment. A comment that began on an earlier line is outside
/// this function's view.
fn span_in_comment(dialect: &Dialect, line: &str, start: usize, end: usize) -> bool {
    span_inside(&line_regions(dialect, line).comments, line, start, end)
}

/// Whether `[start, end)` lies entirely inside one of `ranges`.
fn span_inside(ranges: &[(usize, usize)], line: &str, start: usize, end: usize) -> bool {
    if start >= end
        || end > line.len()
        || !line.is_char_boundary(start)
        || !line.is_char_boundary(end)
    {
        return false;
    }
    ranges.iter().any(|(from, to)| start >= *from && end <= *to)
}

/// String and comment interiors on one line.
///
/// Each range excludes its delimiters. An unclosed string or block comment
/// runs to the end of the line. A line comment runs from after its marker to
/// the end of the line.
struct LineRegions {
    strings: Vec<(usize, usize)>,
    comments: Vec<(usize, usize)>,
}

/// The string and comment interiors of `line`.
fn line_regions(dialect: &Dialect, line: &str) -> LineRegions {
    let mut regions = LineRegions {
        strings: Vec::new(),
        comments: Vec::new(),
    };
    let mut index = 0;
    while index < line.len() {
        let rest = &line[index..];
        if !dialect.line_comment.is_empty() && rest.starts_with(dialect.line_comment) {
            let interior = index + dialect.line_comment.len();
            if interior < line.len() {
                regions.comments.push((interior, line.len()));
            }
            break;
        }
        if let Some(comment) = dialect.block_comment {
            if !comment.start.is_empty()
                && !comment.end.is_empty()
                && rest.starts_with(comment.start)
            {
                let after = index + comment.start.len();
                let Some(character) = line[after..].chars().next() else {
                    break;
                };
                if line[after..].starts_with(comment.end) {
                    index = after + comment.end.len();
                    continue;
                }
                let close = widen(
                    &Span::simple(line, after..after + character.len_utf8()),
                    |_, context| match context.edge {
                        Edge::Start => context.span.start > after,
                        Edge::End => !context.line[context.span.end..].starts_with(comment.end),
                    },
                )
                .map(|span| span.range().end)
                .unwrap_or(after);
                if line[close..].starts_with(comment.end) {
                    if after < close {
                        regions.comments.push((after, close));
                    }
                    index = close + comment.end.len();
                } else {
                    if after < line.len() {
                        regions.comments.push((after, line.len()));
                    }
                    break;
                }
                continue;
            }
        }
        let Some(delimiter) = opening_string(dialect, rest) else {
            let Some(character) = rest.chars().next() else {
                break;
            };
            index += character.len_utf8();
            continue;
        };
        let content_at = index + delimiter.start.len();
        match closing_string(dialect, line, content_at, delimiter.end) {
            Some(close_at) => {
                regions.strings.push((content_at, close_at));
                index = close_at + delimiter.end.len();
            }
            None => {
                regions.strings.push((content_at, line.len()));
                break;
            }
        }
    }
    regions
}

/// The byte index of a line-comment marker outside a string.
///
/// The marker runs to the end of the line. A marker inside a string is not a
/// comment, so `//` inside `"http://..."` stays part of the string. A block
/// comment is not this marker. A line with no line comment returns `None`.
pub(crate) fn line_comment_marker(dialect: &Dialect, line: &str) -> Option<usize> {
    let marker = dialect.line_comment;
    if marker.is_empty() {
        return None;
    }
    line_regions(dialect, line)
        .comments
        .iter()
        .find_map(|&(from, to)| {
            if to != line.len() {
                return None;
            }
            let at = from.checked_sub(marker.len())?;
            if line.get(at..from) == Some(marker) {
                Some(at)
            } else {
                None
            }
        })
}

/// The longest string delimiter that `rest` starts with.
fn opening_string<'a>(dialect: &'a Dialect, rest: &str) -> Option<&'a StringDelimiter> {
    dialect
        .string_delimiters
        .iter()
        .filter(|delimiter| !delimiter.start.is_empty() && rest.starts_with(delimiter.start))
        .max_by_key(|delimiter| delimiter.start.len())
}

/// The byte offset where `end` closes the string that contains `line[from..]`.
///
/// An escape consumes itself and the next character, so that character cannot
/// start the closing delimiter. No closing delimiter leaves the string open.
fn closing_string(dialect: &Dialect, line: &str, from: usize, end: &str) -> Option<usize> {
    if end.is_empty() {
        return None;
    }
    let rest = line.get(from..)?;
    if rest.starts_with(end) {
        return Some(from);
    }
    let character = rest.chars().next()?;
    let span = widen(
        &Span::simple(line, from..from + character.len_utf8()),
        |character, context| {
            if context.edge == Edge::Start {
                return context.span.start > from;
            }
            if let Some(escape) = dialect.string_escape {
                if character == escape
                    || character_is_escaped(context.line, context.span.end, escape)
                {
                    return true;
                }
            }
            !context.line[context.span.end..].starts_with(end)
        },
    )?;
    let close = span.range().end;
    line[close..].starts_with(end).then_some(close)
}

/// An updated sequence within a line of text.
/// Includes both the original and updated values.
pub(crate) struct Span<'a> {
    /// The whole original line.
    pub(crate) original_line: &'a str,
    /// The whole updated line.
    ///
    /// A span with no updated text is reading one line, and this is that line.
    pub(crate) updated_line: &'a str,
    /// Byte offset where the original side starts on `original_line`.
    pub(crate) original_start: usize,
    /// Byte offset where the updated side starts on `updated_line`.
    ///
    /// An earlier span that grows or shrinks moves this offset. The offset is
    /// recorded even when it is the same as the original side.
    pub(crate) updated_start: usize,
    /// This span's text on `original_line`: the original side of a change, or
    /// the only text when there is no second version.
    pub(crate) original_text: Option<&'a str>,
    /// The updated side of a change, on `updated_line`.
    pub(crate) updated_text: Option<&'a str>,
    /// Whether either side of the span lies inside a string.
    pub(crate) in_string: bool,
    /// Whether either side of the span lies inside a comment.
    pub(crate) in_comment: bool,
}

impl<'a> Span<'a> {
    /// A span for reading one line, when there is nothing to compare it with.
    pub(crate) fn simple(line: &'a str, range: std::ops::Range<usize>) -> Self {
        Self {
            original_line: line,
            updated_line: line,
            original_start: range.start,
            updated_start: range.start,
            original_text: line.get(range),
            updated_text: None,
            in_string: false,
            in_comment: false,
        }
    }

    /// The byte length of `original_text`.
    ///
    /// Absent text has length 0.
    pub(crate) fn original_len(&self) -> usize {
        self.original_text.map(str::len).unwrap_or(0)
    }

    /// The byte range of this span's text on `original_line`.
    ///
    /// Absent text covers nothing.
    pub(crate) fn range(&self) -> std::ops::Range<usize> {
        self.original_start..self.original_start + self.original_len()
    }
}

/// Every non-overlapping copy of `text` on `line`.
///
/// The end is the byte just past that copy. An empty `text` has no copies.
pub(crate) fn text_ranges(line: &str, text: &str) -> Vec<(usize, usize)> {
    occurrence_starts(line, text)
        .into_iter()
        .map(|start| (start, start + text.len()))
        .collect()
}

/// The start of each non-overlapping copy of `text`.
fn occurrence_starts(line: &str, text: &str) -> Vec<usize> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut starts = Vec::new();
    let mut from = 0;
    while from < line.len() {
        let Some(at) = line[from..].find(text) else {
            break;
        };
        let start = from + at;
        starts.push(start);
        let next = start + text.len();
        if next <= from {
            break;
        }
        from = next;
    }
    starts
}

/// Which edge of a span [`widen`] is about to extend.
///
/// The two edges can stop on different characters. A bracketed path stops at
/// `<` on the start and at `>` on the end.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Edge {
    /// The character immediately before the span.
    Start,
    /// The character immediately after the span.
    End,
}

/// The line and the ranges that go with one character of a widen walk.
///
/// The seed stays the range the walk started from. The span is the text
/// already accepted, and it moves at `edge`. The line is where that character
/// was read.
pub(crate) struct WidenContext<'a> {
    /// The line the character was read from.
    pub(crate) line: &'a str,
    /// The range this walk started from.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) seed: std::ops::Range<usize>,
    /// The byte range already accepted.
    pub(crate) span: std::ops::Range<usize>,
    /// The edge about to move.
    pub(crate) edge: Edge,
}

/// The character rule [`widen`] applies.
///
/// A closure of this shape is one, so a caller passes the closure it already
/// has. The closure stays its own type. It sees the next character and the
/// [`WidenContext`] for that character.
pub(crate) trait Acceptor: for<'a> Fn(char, &WidenContext<'a>) -> bool {}

impl<F: for<'a> Fn(char, &WidenContext<'a>) -> bool> Acceptor for F {}

/// Both sides of `span`, grown through the characters `accept` allows.
///
/// Each side is read from its own whole line. A span with no updated text
/// grows on the original line only. An empty side steps one character onto
/// the text beside the gap, in the direction the other side grew, and then
/// grows. `None` means the characters do not match `accept`.
pub(crate) fn widen<'a>(span: &Span<'a>, accept: impl Acceptor) -> Option<Span<'a>> {
    let original_seed = span.original_start..span.original_start + span.original_len();
    let original = widened_range(span.original_line, original_seed.clone(), &accept);
    let Some(updated_text) = span.updated_text else {
        let grown = original?;
        return Some(Span::simple(span.original_line, grown));
    };
    let updated_seed = span.updated_start..span.updated_start + updated_text.len();
    let updated = widened_range(span.updated_line, updated_seed.clone(), &accept);
    let (original, updated) = stepped_sides(
        span,
        original_seed,
        original,
        updated_seed,
        updated,
        &accept,
    )?;
    Some(Span {
        original_line: span.original_line,
        updated_line: span.updated_line,
        original_start: original.start,
        updated_start: updated.start,
        original_text: span.original_line.get(original),
        updated_text: span.updated_line.get(updated),
        in_string: false,
        in_comment: false,
    })
}

/// Both sides, after an empty side has stepped beside the other side's growth.
///
/// A side that already matches stays as it is. An empty side takes one
/// character in the direction the other side grew, then grows. A side with
/// text that does not match has no step.
fn stepped_sides(
    span: &Span<'_>,
    original_seed: std::ops::Range<usize>,
    original: Option<std::ops::Range<usize>>,
    updated_seed: std::ops::Range<usize>,
    updated: Option<std::ops::Range<usize>>,
    accept: &impl Acceptor,
) -> Option<(std::ops::Range<usize>, std::ops::Range<usize>)> {
    match (original, updated) {
        (Some(original), Some(updated)) => Some((original, updated)),
        (None, Some(updated)) if original_seed.is_empty() => {
            let stepped = step_beside(
                span.original_line,
                original_seed.start,
                &updated,
                &updated_seed,
            )?;
            let original = widened_range(span.original_line, stepped, accept)?;
            Some((original, updated))
        }
        (Some(original), None) if updated_seed.is_empty() => {
            let stepped = step_beside(
                span.updated_line,
                updated_seed.start,
                &original,
                &original_seed,
            )?;
            let updated = widened_range(span.updated_line, stepped, accept)?;
            Some((original, updated))
        }
        _ => None,
    }
}

/// One line, grown through the characters `accept` allows.
///
/// `None` means `range` is empty, it is not on the line, or a character
/// already inside it fails `accept`.
fn widened_range(
    line: &str,
    mut range: std::ops::Range<usize>,
    accept: &impl Acceptor,
) -> Option<std::ops::Range<usize>> {
    let seed = range.clone();
    if !can_be_widened(line, seed.clone(), accept) {
        return None;
    }
    while range.start > 0 {
        let Some(character) = line[..range.start].chars().next_back() else {
            break;
        };
        if !accept(
            character,
            &WidenContext {
                line,
                seed: seed.clone(),
                span: range.clone(),
                edge: Edge::Start,
            },
        ) {
            break;
        }
        range.start -= character.len_utf8();
    }
    while range.end < line.len() {
        let Some(character) = line[range.end..].chars().next() else {
            break;
        };
        if !accept(
            character,
            &WidenContext {
                line,
                seed: seed.clone(),
                span: range.clone(),
                edge: Edge::End,
            },
        ) {
            break;
        }
        range.end += character.len_utf8();
    }
    Some(range)
}

/// One character beside `gap`, in the direction `grown` passed `seed`.
///
/// Growth toward the start of the line steps back. Growth toward the end
/// steps forward. A side that grew both ways steps back. A side that did not
/// grow past its own text has no character to step onto.
fn step_beside(
    line: &str,
    gap: usize,
    grown: &std::ops::Range<usize>,
    seed: &std::ops::Range<usize>,
) -> Option<std::ops::Range<usize>> {
    if gap > line.len() || !line.is_char_boundary(gap) {
        return None;
    }
    let back = grown.start < seed.start;
    let forward = grown.end > seed.end;
    if back {
        let character = line[..gap].chars().next_back()?;
        let start = gap - character.len_utf8();
        Some(start..gap)
    } else if forward {
        let character = line[gap..].chars().next()?;
        Some(gap..gap + character.len_utf8())
    } else {
        None
    }
}

/// Whether `widen` can take `span`.
///
/// The span has to be text, and every character of it has to pass `accept`.
/// An empty span has no text.
fn can_be_widened(line: &str, span: std::ops::Range<usize>, accept: &impl Acceptor) -> bool {
    let Some(text) = line.get(span.clone()) else {
        return false;
    };
    let mut characters = text.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    let after_first = span.start + first.len_utf8();
    if !accept(
        first,
        &WidenContext {
            line,
            seed: span.clone(),
            span: after_first..after_first,
            edge: Edge::Start,
        },
    ) {
        return false;
    }
    let mut covered = span.start..after_first;
    for character in characters {
        if !accept(
            character,
            &WidenContext {
                line,
                seed: span.clone(),
                span: covered.clone(),
                edge: Edge::End,
            },
        ) {
            return false;
        }
        covered.end += character.len_utf8();
    }
    true
}

/// The character rule for a list of characters.
///
/// A character belongs when it is in the list. The edge and the span do not
/// change that, so the same characters belong on either side.
#[cfg_attr(not(test), allow(dead_code))]
fn characters_acceptor<'a>(characters: &'a str) -> impl Acceptor + 'a {
    move |character, _context| characters.contains(character)
}

/// The listed keyword that contains `span`.
///
/// The span is the starting text, one character or a longer span. The word
/// grows through the identifier characters, so the finished word is the whole
/// name. The widened span is kept when that name is one of the listed
/// spellings. Its text is the spelling and its start is where the name sits.
/// A longer name is a different word, so there is no span.
pub(crate) fn keyword_at<'a>(
    characters: &IdentifierCharacters,
    span: &Span<'a>,
    keywords: &[&str],
) -> Option<Span<'a>> {
    let word = widen(span, name_acceptor(characters))?;
    let text = word.original_text?;
    if keywords.contains(&text) {
        return Some(word);
    }
    None
}

/// The listed qualifier that begins at `at`.
///
/// The qualifier grows forward through the characters of one listed spelling.
/// It does not grow backward. A spelling the line does not contain in full is
/// not a qualifier.
pub(crate) fn qualifier_at<'a>(line: &'a str, at: usize, qualifiers: &[&str]) -> Option<&'a str> {
    if at >= line.len() || !line.is_char_boundary(at) {
        return None;
    }
    let seed = line[at..].chars().next()?;
    let span = widen(
        &Span::simple(line, at..at + seed.len_utf8()),
        qualifier_acceptor(qualifiers),
    )?;
    if span.original_start != at {
        return None;
    }
    let text = span.original_text?;
    if qualifiers.contains(&text) {
        return Some(text);
    }
    None
}

/// The character rule for a listed qualifier.
///
/// A character belongs while the text from the start of the qualifier through
/// that character is a prefix of one listed spelling. The qualifier does not
/// grow backward.
fn qualifier_acceptor<'a>(qualifiers: &'a [&str]) -> impl Acceptor + 'a {
    move |character, context| {
        let (start, end) = match context.edge {
            Edge::Start => {
                if context.span.start != context.span.end {
                    return false;
                }
                let Some(start) = context.span.start.checked_sub(character.len_utf8()) else {
                    return false;
                };
                (start, context.span.start)
            }
            Edge::End => (context.span.start, context.span.end + character.len_utf8()),
        };
        let Some(text) = context.line.get(start..end) else {
            return false;
        };
        qualifiers
            .iter()
            .any(|qualifier| !qualifier.is_empty() && qualifier.starts_with(text))
    }
}

/// `span` grown back across `prefix` when the keyword there is negatable.
///
/// The prefix is its own mark, immediately before the keyword. A prefix that
/// is the tail of a name does not count. A keyword that is not negatable
/// stays as it is.
pub(crate) fn widen_negated(
    characters: &IdentifierCharacters,
    line: &str,
    span: std::ops::Range<usize>,
    prefix: &str,
    negatable: &[&str],
) -> std::ops::Range<usize> {
    let Some(word) = line.get(span.start..span.end) else {
        return span;
    };
    if prefix.is_empty() || !negatable.iter().any(|keyword| *keyword == word) {
        return span;
    }
    let Some(start) = span.start.checked_sub(prefix.len()) else {
        return span;
    };
    if !line.is_char_boundary(start) || line.get(start..span.start) != Some(prefix) {
        return span;
    }
    let glued = line[..start]
        .chars()
        .next_back()
        .is_some_and(|character| characters.continues(character));
    if glued {
        return span;
    }
    start..span.end
}

/// The directive `mark` + `name` that contains `at`.
///
/// `name` is a whole word. `mark` is the character immediately before that
/// word, as `#` is immediately before `include` in ANSI C. The match begins
/// on `mark`.
pub(crate) fn directive_at<'a>(
    characters: &IdentifierCharacters,
    line: &'a str,
    at: usize,
    name: &str,
    mark: char,
) -> Option<&'a str> {
    if at >= line.len() || !line.is_char_boundary(at) || name.is_empty() {
        return None;
    }
    let word_at = if line[at..].starts_with(mark) {
        at + mark.len_utf8()
    } else {
        at
    };
    let seed = line.get(word_at..)?.chars().next()?;
    let span = widen(
        &Span::simple(line, word_at..word_at + seed.len_utf8()),
        name_acceptor(characters),
    )?;
    let text = span.original_text?;
    if text != name {
        return None;
    }
    let before = line[..span.original_start].chars().next_back()?;
    if before != mark {
        return None;
    }
    let mark_at = span.original_start - before.len_utf8();
    Some(&line[mark_at..span.original_start + text.len()])
}

/// Whether an escape immediately before `at` consumes the character there.
///
/// An odd run of `escape` consumes that character, so `\"` stays inside a
/// string whose closer is `"`.
pub(crate) fn character_is_escaped(line: &str, at: usize, escape: char) -> bool {
    let mut count = 0;
    let mut index = at;
    while index > 0 {
        let Some(character) = line[..index].chars().next_back() else {
            break;
        };
        if character != escape {
            break;
        }
        count += 1;
        index -= character.len_utf8();
    }
    count % 2 == 1
}

/// The character rule for a name.
///
/// A digit continues a name and cannot open one. On the start edge it belongs
/// only while an opening character remains further left, so `foo2` and `f2oo`
/// are one name and the `2` in `2foo` is not.
fn name_acceptor<'a>(characters: &'a IdentifierCharacters) -> impl Acceptor + 'a {
    move |character, context| {
        if !characters.continues(character) {
            return false;
        }
        if context.edge == Edge::End || characters.starts(character) {
            return true;
        }
        let before = context.span.start - character.len_utf8();
        context.line[..before]
            .chars()
            .rev()
            .take_while(|earlier| characters.continues(*earlier))
            .any(|earlier| characters.starts(earlier))
    }
}

/// The next identifier in `text`, and the text that follows it.
pub(crate) fn next_word<'a>(
    characters: &IdentifierCharacters,
    text: &'a str,
) -> Option<(&'a str, &'a str)> {
    let first = text.chars().next()?;
    if !characters.starts(first) {
        return None;
    }
    let name = widen(
        &Span::simple(text, 0..first.len_utf8()),
        name_acceptor(characters),
    )?;
    let word = name.original_text?;
    Some((word, &text[name.original_start + word.len()..]))
}

/// The last identifier in `text`.
///
/// `count *pkg.Count` yields `Count`.
pub(crate) fn last_identifier<'a>(
    characters: &IdentifierCharacters,
    text: &'a str,
) -> Option<&'a str> {
    let mut rest = text;
    let mut found = None;
    while !rest.is_empty() {
        let trimmed = whitespace::trim_ascii_blank_start(rest);
        if trimmed.len() != rest.len() {
            rest = trimmed;
            continue;
        }
        if let Some((word, after)) = next_word(characters, rest) {
            found = Some(word);
            rest = after;
            continue;
        }
        let character = rest.chars().next()?;
        rest = &rest[character.len_utf8()..];
    }
    found
}

/// Whether `text` holds an identifier.
pub(crate) fn contains_identifier(characters: &IdentifierCharacters, text: &str) -> bool {
    let mut rest = text;
    while !rest.is_empty() {
        if next_word(characters, rest).is_some() {
            return true;
        }
        let Some(character) = rest.chars().next() else {
            return false;
        };
        rest = &rest[character.len_utf8()..];
    }
    false
}

/// The span ending at `at` and covering the identifier before it.
///
/// Blanks between that identifier and `at` stay in the span. The span is only
/// those blanks, or empty, when no identifier is there.
fn preceding_name(
    characters: &IdentifierCharacters,
    line: &str,
    at: usize,
) -> std::ops::Range<usize> {
    if at > line.len() || !line.is_char_boundary(at) {
        return at..at;
    }
    let Some(character) = line[..at].chars().next_back() else {
        return at..at;
    };
    let start = at - character.len_utf8();
    widen(&Span::simple(line, start..at), |character, context| {
        if context.edge != Edge::Start {
            return false;
        }
        let inside = &context.line[context.span.start..context.span.end];
        if inside.chars().all(whitespace::is_ascii_blank) {
            whitespace::is_ascii_blank(character) || characters.continues(character)
        } else {
            characters.continues(character)
        }
    })
    .map(|span| span.range())
    .unwrap_or(at..at)
}

/// The identifier that ends immediately before the first `(`, and the text before it.
///
/// `int *step(void)` yields `step` and the text `int *`.
pub(crate) fn identifier_before_paren<'a>(
    characters: &IdentifierCharacters,
    header: &'a str,
) -> Option<(&'a str, &'a str)> {
    let paren = header.find('(')?;
    let span = preceding_name(characters, header, paren);
    let name = header[span.start..span.end].trim_end_matches(whitespace::is_ascii_blank);
    let first = name.chars().next()?;
    if !characters.starts(first) {
        return None;
    }
    Some((name, &header[..span.start]))
}

/// `line` up to its line comment.
///
/// An empty mark leaves the line whole. A mark inside a string is still the cut.
pub(crate) fn before_line_comment<'a>(mark: &str, line: &'a str) -> &'a str {
    if mark.is_empty() {
        return line;
    }
    match line.find(mark) {
        Some(index) => &line[..index],
        None => line,
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::{
        character_is_escaped, characters_acceptor, directive_at, find_changed_spans, keyword_at,
        name_acceptor, qualifier_at, span_in_comment, span_in_string, widen, widen_negated,
        Acceptor, Edge, Span, WidenContext,
    };
    use crate::dialect::{IdentifierCharacters, ANSI_C, JAVASCRIPT, PYTHON, RUST};

    /// The spelling and where that whole name starts.
    fn keyword_place<'a>(
        characters: &IdentifierCharacters,
        line: &'a str,
        range: std::ops::Range<usize>,
        keywords: &[&str],
    ) -> Option<(&'a str, usize)> {
        let span = keyword_at(characters, &Span::simple(line, range), keywords)?;
        Some((span.original_text?, span.original_start))
    }

    #[test]
    fn original_len_counts_the_bytes_of_the_text() {
        let span = Span::simple("préfix", 0..4);
        assert_eq!(span.original_text, Some("pré"));
        assert_eq!(span.original_len(), 4);

        let missing = Span::simple("préfix", 8..9);
        assert!(missing.original_text.is_none());
        assert_eq!(missing.original_len(), 0);
    }

    #[test]
    fn widen_reads_both_lines_of_one_change() {
        let original_line = "let n = something;";
        let updated_line = "let n = some;";
        let span = &find_changed_spans(original_line, updated_line)[0];
        assert_eq!(span.original_line, original_line);
        assert_eq!(span.updated_line, updated_line);
        let alphabetic = |character: char, _: &WidenContext| character.is_alphabetic();
        let widened = widen(span, alphabetic).unwrap();
        assert_eq!(widened.original_line, original_line);
        assert_eq!(widened.updated_line, updated_line);
        assert_eq!(widened.original_text, Some("something"));
        assert_eq!(widened.updated_text, Some("some"));
        assert_eq!(
            widened.original_start,
            original_line.find("something").unwrap()
        );
        assert_eq!(widened.updated_start, updated_line.find("some").unwrap());

        let original_line = "let n = something;";
        let updated_line = "let n = thing;";
        let span = &find_changed_spans(original_line, updated_line)[0];
        let widened = widen(span, alphabetic).unwrap();
        assert_eq!(widened.original_text, Some("something"));
        assert_eq!(widened.updated_text, Some("thing"));
        assert_eq!(widened.updated_start, updated_line.find("thing").unwrap());

        let characters = &RUST.identifier_characters;
        let original_line = "let n = x2foo;";
        let updated_line = "let n = 2foo;";
        let span = &find_changed_spans(original_line, updated_line)[0];
        assert!(widen(span, name_acceptor(characters)).is_none());

        let letters = |character: char, _: &WidenContext| character.is_ascii_alphabetic();
        let span = &find_changed_spans("abX", "ab2")[0];
        assert!(widen(span, letters).is_none());

        let mut both_empty = Span::simple("ab", 1..1);
        both_empty.updated_text = Some("");
        assert!(widen(&both_empty, letters).is_none());
    }

    #[test]
    fn the_context_keeps_the_seed_while_the_span_grows() {
        let original_line = "abX";
        let updated_line = "abY";
        let seed = 2..3;
        let widened = widen_pair(
            original_line,
            seed.clone(),
            updated_line,
            seed.clone(),
            |character, context| {
                assert!(context.line == original_line || context.line == updated_line);
                assert_eq!(context.seed, seed);
                character.is_ascii_alphabetic()
            },
        )
        .unwrap();
        assert_eq!(widened.original_text, Some("abX"));
        assert_eq!(widened.updated_text, Some("abY"));
    }

    #[test]
    fn widen_grows_both_ways_through_the_accepted_characters() {
        let line = "let count = 12;";
        let name = line.find("oun").unwrap();
        let mut seed = Span::simple(line, name..name + 3);
        seed.in_string = true;
        seed.in_comment = true;
        let span = widen(&seed, |character, _: &WidenContext| {
            character.is_ascii_alphanumeric() || character == '_'
        })
        .unwrap();
        assert_eq!(span.original_line, line);
        assert_eq!(span.updated_line, line);
        assert_eq!(span.original_text, Some("count"));
        assert!(span.updated_text.is_none());
        assert_eq!(span.updated_start, span.original_start);
        assert!(!span.in_string);
        assert!(!span.in_comment);

        let digit = line.find('1').unwrap();
        let span = widen(
            &Span::simple(line, digit..digit + 1),
            |character, _: &WidenContext| character.is_ascii_digit(),
        )
        .unwrap();
        assert_eq!(span.original_text, Some("12"));

        let signed = "count-1";
        let digit = signed.rfind('1').unwrap();
        let span = widen(
            &Span::simple(signed, digit..digit + 1),
            |character, _: &WidenContext| character.is_ascii_digit() || character == '-',
        )
        .unwrap();
        assert_eq!(span.original_text, Some("-1"));
    }

    #[test]
    fn widen_counts_a_character_and_stops_at_the_line() {
        let line = "préfix";
        let accent = line.find('é').unwrap();
        let span = widen(
            &Span::simple(line, accent..accent + 'é'.len_utf8()),
            |character, _: &WidenContext| character.is_alphabetic(),
        )
        .unwrap();
        assert_eq!(span.original_text, Some("préfix"));

        let span = widen(&Span::simple("abc", 1..2), |character, _: &WidenContext| {
            character.is_ascii_alphabetic()
        })
        .unwrap();
        assert_eq!(span.range(), 0..3);
    }

    #[test]
    fn an_empty_span_is_not_widened() {
        let span = widen(&Span::simple("", 0..0), |character, _: &WidenContext| {
            character.is_ascii_alphabetic()
        });
        assert!(span.is_none());
        assert!(
            widen(&Span::simple("abc", 5..6), |character, _: &WidenContext| {
                character.is_ascii_alphabetic()
            },)
            .is_none()
        );
    }

    #[test]
    fn an_empty_side_steps_beside_the_gap() {
        let widened = widened_change("let n = something;", "let n = some;");
        assert_eq!(widened.original_text, Some("something"));
        assert_eq!(widened.updated_text, Some("some"));
        assert_eq!(widened.updated_start, "let n = some;".find("some").unwrap());

        let widened = widened_change("let n = something;", "let n = thing;");
        assert_eq!(widened.original_text, Some("something"));
        assert_eq!(widened.updated_text, Some("thing"));
        assert_eq!(
            widened.updated_start,
            "let n = thing;".find("thing").unwrap()
        );

        let widened = widened_change("préfix", "pré");
        assert_eq!(widened.original_text, Some("préfix"));
        assert_eq!(widened.updated_text, Some("pré"));
        assert_eq!(widened.updated_start, 0);

        let widened = widened_change("préfix", "fix");
        assert_eq!(widened.original_text, Some("préfix"));
        assert_eq!(widened.updated_text, Some("fix"));
        assert_eq!(widened.updated_start, 0);

        let only_a = |character: char, _: &WidenContext| character == 'a';
        assert!(widen_pair("1a2", 1..2, "12", 1..1, only_a).is_none());
    }

    #[test]
    fn two_sides_with_text_widen_without_a_step() {
        let letters = |character: char, _: &WidenContext| character.is_ascii_alphabetic();
        let widened = widen_pair("abX", 2..3, "abY", 2..3, &letters).unwrap();
        assert_eq!(widened.original_text, Some("abX"));
        assert_eq!(widened.updated_text, Some("abY"));

        assert!(widen_pair("abX", 2..3, "ab2", 2..3, &letters).is_none());
    }

    /// The one changed span, widened through letters on both lines.
    fn widened_change<'a>(original_line: &'a str, updated_line: &'a str) -> Span<'a> {
        let span = &find_changed_spans(original_line, updated_line)[0];
        let alphabetic = |character: char, _: &WidenContext| character.is_alphabetic();
        widen(span, alphabetic).unwrap()
    }

    /// Both sides of one span, grown by `accept`.
    fn widen_pair<'a>(
        original_line: &'a str,
        original: std::ops::Range<usize>,
        updated_line: &'a str,
        updated: std::ops::Range<usize>,
        accept: impl Acceptor,
    ) -> Option<Span<'a>> {
        let mut span = Span::simple(original_line, original);
        span.updated_line = updated_line;
        span.updated_start = updated.start;
        span.updated_text = updated_line.get(updated);
        widen(&span, accept)
    }

    #[test]
    fn widen_uses_a_different_marker_on_each_edge() {
        let line = "#include <stdio.h>";
        let interior = line.find("stdio").unwrap();
        let span = widen(
            &Span::simple(line, interior..interior + "stdio".len()),
            |_, context| match context.edge {
                Edge::Start => !context.line[..context.span.start].ends_with('<'),
                Edge::End => !context.line[context.span.end..].starts_with('>'),
            },
        )
        .unwrap();
        assert_eq!(span.original_text, Some("stdio.h"));
    }

    #[test]
    fn widen_keeps_an_escaped_closer_and_stops_at_a_longer_marker() {
        let quoted = "\"say \\\"hi\\\"\"";
        let span = widen(&Span::simple(quoted, 1..2), |character, context| {
            if context.edge == Edge::Start {
                return context.span.start > 1;
            }
            if character == '\\' || character_is_escaped(context.line, context.span.end, '\\') {
                return true;
            }
            !context.line[context.span.end..].starts_with('"')
        })
        .unwrap();
        assert_eq!(span.original_text, Some("say \\\"hi\\\""));

        let triple = "\"\"\"hello \"there\"\"\"";
        let span = widen(&Span::simple(triple, 3..4), |_, context| {
            match context.edge {
                Edge::Start => context.span.start > 3,
                Edge::End => !context.line[context.span.end..].starts_with("\"\"\""),
            }
        })
        .unwrap();
        assert_eq!(span.original_text, Some("hello \"there"));
    }

    #[test]
    fn a_middle_digit_stays_inside_the_name() {
        let characters = &RUST.identifier_characters;
        let line = "f2oo";
        let digit = line.find('2').unwrap();
        let span = widen(
            &Span::simple(line, digit..digit + 1),
            name_acceptor(characters),
        )
        .unwrap();
        assert_eq!(span.original_text, Some("f2oo"));

        let line = "2foo";
        let digit = line.find('2').unwrap();
        assert!(widen(
            &Span::simple(line, digit..digit + 1),
            name_acceptor(characters),
        )
        .is_none());
        let name = line.find('f').unwrap();
        let span = widen(
            &Span::simple(line, name..name + 1),
            name_acceptor(characters),
        )
        .unwrap();
        assert_eq!(span.original_text, Some("foo"));
    }

    #[test]
    fn a_character_list_accepts_only_those_characters() {
        let line = "ab1c";
        let span = widen(&Span::simple(line, 0..1), characters_acceptor("abc")).unwrap();
        assert_eq!(span.original_text, Some("ab"));
        let span = widen(&Span::simple(line, 3..4), characters_acceptor("abc")).unwrap();
        assert_eq!(span.original_text, Some("c"));
    }

    #[test]
    fn a_keyword_is_a_listed_spelling_of_the_whole_name() {
        let characters = &RUST.identifier_characters;
        let keywords = &["pub", "use", "true"];
        let digit = characters
            .continue_with
            .chars()
            .find(|character| !characters.starts(*character))
            .expect("a digit continues a name and cannot open one");
        let starter = characters
            .start
            .chars()
            .next()
            .expect("a name has an opening character");

        for keyword in *keywords {
            assert_eq!(
                keyword_place(characters, keyword, 0..1, keywords),
                Some((keyword, 0))
            );
            assert_eq!(keyword_place(characters, keyword, 0..0, keywords), None);
            let tail = keyword.chars().next_back().unwrap().len_utf8();
            let inside = keyword.len() - tail;
            if inside > 0 {
                assert_eq!(
                    keyword_place(characters, keyword, inside..keyword.len(), keywords),
                    Some((keyword, 0))
                );
            }

            for character in characters.continue_with.chars() {
                let line = format!("{keyword}{character}");
                assert_eq!(
                    keyword_place(characters, &line, 0..1, keywords),
                    None,
                    "{line}"
                );
                assert_eq!(
                    keyword_place(characters, &line, 0..keyword.len(), keywords),
                    None,
                    "{line}"
                );
            }
            for character in characters.start.chars() {
                let line = format!("{character}{keyword}");
                let at = character.len_utf8();
                assert_eq!(
                    keyword_place(characters, &line, at..at + 1, keywords),
                    None,
                    "{line}"
                );
            }
            let ahead = format!("{digit}{keyword}");
            let at = digit.len_utf8();
            assert_eq!(
                keyword_place(characters, &ahead, at..at + 1, keywords),
                Some((keyword, at)),
                "{ahead}"
            );
            let glued = format!("{starter}{digit}{keyword}");
            let at = starter.len_utf8() + digit.len_utf8();
            assert_eq!(
                keyword_place(characters, &glued, at..at + 1, keywords),
                None,
                "{glued}"
            );

            for character in [' ', '(', ';', '.', '#', '-'] {
                assert!(!characters.continues(character));
                let after = format!("{keyword}{character}");
                assert_eq!(
                    keyword_place(characters, &after, 0..1, keywords),
                    Some((keyword, 0)),
                    "{after}"
                );
                let before = format!("{character}{keyword}");
                let at = character.len_utf8();
                assert_eq!(
                    keyword_place(characters, &before, at..at + 1, keywords),
                    Some((keyword, at)),
                    "{before}"
                );
            }
        }

        let javascript = &JAVASCRIPT.identifier_characters;
        let marker = '$';
        assert!(javascript.starts(marker) && javascript.continues(marker));
        assert!(!characters.continues(marker));
        let after = format!("pub{marker}");
        let before = format!("{marker}pub");
        let at = marker.len_utf8();
        assert_eq!(keyword_place(javascript, &after, 0..1, keywords), None);
        assert_eq!(
            keyword_place(javascript, &before, at..at + 1, keywords),
            None
        );
        assert_eq!(
            keyword_place(characters, &after, 0..1, keywords),
            Some(("pub", 0))
        );
        assert_eq!(
            keyword_place(characters, &before, at..at + 1, keywords),
            Some(("pub", at))
        );
        assert_eq!(
            keyword_place(characters, "use old::path::Item;", 0..1, keywords),
            Some(("use", 0))
        );
        assert_eq!(
            keyword_place(characters, "pub(crate) fn hidden() {}", 0..1, keywords),
            Some(("pub", 0))
        );
        assert_eq!(
            keyword_place(characters, "pub fn hidden() {}", 0..3, keywords),
            Some(("pub", 0))
        );
        assert_eq!(keyword_place(characters, "bus stop;", 0..3, keywords), None);
        assert_eq!(
            keyword_place(characters, "#include <stdio.h>", 0..1, keywords),
            None
        );
        let one_line = Span::simple("pub fn", 0..3);
        assert!(one_line.updated_text.is_none());
        assert_eq!(one_line.updated_start, one_line.original_start);
        let found = keyword_at(characters, &one_line, keywords).expect("pub");
        assert_eq!(found.original_text, Some("pub"));
        assert_eq!(found.original_start, 0);
    }

    #[test]
    fn a_listed_qualifier_follows_the_keyword() {
        let qualifiers = &["(crate)", "(super)", "(self)"];
        let line = "pub(crate) fn hidden() {}";
        assert_eq!(qualifier_at(line, "pub".len(), qualifiers), Some("(crate)"));

        let line = "pub fn hidden() {}";
        assert_eq!(qualifier_at(line, "pub".len(), qualifiers), None);

        let line = "pub(in crate::util) fn hidden() {}";
        assert_eq!(qualifier_at(line, "pub".len(), qualifiers), None);

        let line = "pub(self) async fn hidden() {}";
        assert_eq!(qualifier_at(line, "pub".len(), qualifiers), Some("(self)"));
    }

    #[test]
    fn a_negation_prefix_grows_the_keyword_backward() {
        let characters = &RUST.identifier_characters;
        let keyword = "done";
        let prefix = "un-";
        let line = "un-done work";
        let at = line.find(keyword).unwrap();
        let span = widen_negated(characters, line, at..at + keyword.len(), prefix, &[keyword]);
        assert_eq!(&line[span], "un-done");

        let span = widen_negated(characters, line, at..at + keyword.len(), prefix, &["other"]);
        assert_eq!(&line[span], keyword);

        let line = "xun-done";
        let at = line.find(keyword).unwrap();
        let span = widen_negated(characters, line, at..at + keyword.len(), prefix, &[keyword]);
        assert_eq!(&line[span], keyword);
    }

    #[test]
    fn directive_at_takes_the_mark_and_the_word() {
        let characters = &ANSI_C.identifier_characters;
        let line = "#include <stdio.h>";
        assert_eq!(
            directive_at(characters, line, 0, "include", '#'),
            Some("#include")
        );
        let inside = line.find("nclude").unwrap();
        assert_eq!(
            directive_at(characters, line, inside, "include", '#'),
            Some("#include")
        );
        assert_eq!(
            directive_at(characters, "include <stdio.h>", 0, "include", '#'),
            None
        );
        assert_eq!(
            directive_at(characters, "#includefoo <stdio.h>", 0, "include", '#'),
            None
        );
        assert_eq!(
            directive_at(characters, "# include <stdio.h>", 0, "include", '#'),
            None
        );
    }

    #[test]
    fn a_span_inside_a_string_follows_the_dialect() {
        let quoted = "let name = \"héllo\";";
        let (start, end) = at(quoted, "héllo");
        assert!(span_in_string(&RUST, quoted, start, end));
        assert!(span_in_string(&ANSI_C, quoted, start, end));
        let (start, end) = at(quoted, "let");
        assert!(!span_in_string(&RUST, quoted, start, end));
        let (start, end) = at(quoted, "\"héllo\"");
        assert!(!span_in_string(&RUST, quoted, start, end));
        let open_quote = quoted.find('"').unwrap();
        assert!(!span_in_string(&RUST, quoted, open_quote, open_quote + 1));
        let close_quote = quoted.rfind('"').unwrap();
        assert!(!span_in_string(&RUST, quoted, close_quote, close_quote + 1));
        let accent = quoted.find('é').unwrap();
        assert!(!span_in_string(&RUST, quoted, accent + 1, accent + 2));
        assert!(!span_in_string(&RUST, quoted, start, start));
        assert!(!span_in_string(&RUST, quoted, end, start));
        assert!(!span_in_string(&RUST, quoted, 0, quoted.len() + 1));

        let escaped = "let name = \"say \\\"hi\\\"\";";
        let (start, end) = at(escaped, "hi");
        assert!(span_in_string(&RUST, escaped, start, end));
        let across = escaped.find("say").unwrap();
        assert!(span_in_string(&RUST, escaped, across, end));

        let unclosed = "let name = \"hello";
        let (start, end) = at(unclosed, "hello");
        assert!(span_in_string(&RUST, unclosed, start, end));

        let commented = "// \"hello\"";
        let (start, end) = at(commented, "hello");
        assert!(!span_in_string(&RUST, commented, start, end));
        let blocked = "/* \"hello\" */";
        let (start, end) = at(blocked, "hello");
        assert!(!span_in_string(&RUST, blocked, start, end));
        let after = "let name = \"yes\"; // \"no\"";
        let (start, end) = at(after, "yes");
        assert!(span_in_string(&RUST, after, start, end));
        let (start, end) = at(after, "no");
        assert!(!span_in_string(&RUST, after, start, end));
        let hidden = "let name = /* \"no\" */ \"yes\";";
        let (start, end) = at(hidden, "no");
        assert!(!span_in_string(&RUST, hidden, start, end));
        let (start, end) = at(hidden, "yes");
        assert!(span_in_string(&RUST, hidden, start, end));
        let marked = "let name = \"hello // there\";";
        let (start, end) = at(marked, "there");
        assert!(span_in_string(&RUST, marked, start, end));

        let pair = "\"ab\" \"cd\"";
        let (start, end) = at(pair, "ab");
        assert!(span_in_string(&RUST, pair, start, end));
        let (start, end) = at(pair, "cd");
        assert!(span_in_string(&RUST, pair, start, end));
        let across = pair.find('b').unwrap();
        let after_c = pair.find('c').unwrap() + 1;
        assert!(!span_in_string(&RUST, pair, across, after_c));

        let singles = "const name = 'hello';";
        let (start, end) = at(singles, "hello");
        assert!(span_in_string(&JAVASCRIPT, singles, start, end));
        assert!(!span_in_string(&RUST, singles, start, end));
        let ticks = "const name = `hello`;";
        let (start, end) = at(ticks, "hello");
        assert!(span_in_string(&JAVASCRIPT, ticks, start, end));
        assert!(!span_in_string(&RUST, ticks, start, end));

        let triple = "text = \"\"\"hello \"there\"\"\"";
        let (start, end) = at(triple, "there");
        assert!(span_in_string(&PYTHON, triple, start, end));
        assert!(!span_in_string(&RUST, triple, start, end));
        let (start, end) = at(triple, "hello \"there");
        assert!(span_in_string(&PYTHON, triple, start, end));
        let hashed = "# \"hello\"";
        let (start, end) = at(hashed, "hello");
        assert!(!span_in_string(&PYTHON, hashed, start, end));
        let inside_hash = "text = \"hello # there\"";
        let (start, end) = at(inside_hash, "there");
        assert!(span_in_string(&PYTHON, inside_hash, start, end));
    }

    #[test]
    fn a_span_inside_a_comment_follows_the_dialect() {
        let line = "let n = 1; // tail";
        let (start, end) = at(line, "tail");
        assert!(span_in_comment(&RUST, line, start, end));
        let (start, end) = at(line, "1");
        assert!(!span_in_comment(&RUST, line, start, end));
        let marker = line.find("//").unwrap();
        assert!(!span_in_comment(&RUST, line, marker, marker + 2));

        let blocked = "/* tail */ let n = 1;";
        let (start, end) = at(blocked, "tail");
        assert!(span_in_comment(&RUST, blocked, start, end));
        assert!(span_in_comment(&ANSI_C, blocked, start, end));
        let (start, end) = at(blocked, "/*");
        assert!(!span_in_comment(&RUST, blocked, start, end));
        let (start, end) = at(blocked, "*/");
        assert!(!span_in_comment(&RUST, blocked, start, end));
        let (start, end) = at(blocked, "1");
        assert!(!span_in_comment(&RUST, blocked, start, end));

        let unclosed = "/* tail";
        let (start, end) = at(unclosed, "tail");
        assert!(span_in_comment(&RUST, unclosed, start, end));

        let quoted = "let s = \"http://tail\";";
        let (start, end) = at(quoted, "tail");
        assert!(!span_in_comment(&RUST, quoted, start, end));
        assert!(span_in_string(&RUST, quoted, start, end));

        let python = "n = 1  # tail";
        let (start, end) = at(python, "tail");
        assert!(span_in_comment(&PYTHON, python, start, end));
        let (start, end) = at(python, "1");
        assert!(!span_in_comment(&PYTHON, python, start, end));
        let hashed = "text = \"hello # there\"";
        let (start, end) = at(hashed, "there");
        assert!(!span_in_comment(&PYTHON, hashed, start, end));
    }

    fn at(line: &str, text: &str) -> (usize, usize) {
        let start = line.find(text).unwrap();
        (start, start + text.len())
    }
}
