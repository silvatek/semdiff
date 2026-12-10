//! Changes read from the changed spans on one line.
//!
//! Each changed span is classified on its own. A blank run is read first.
//! An import path is read before the other kinds, so a name inside that path
//! is the path. A span inside a string or a comment is still passed on. A
//! blank run, a constant, a name, and an expression are not those spans. An
//! import returns none for a comment, and for a string when the dialect does
//! not write the path in one. A span whose whole change sits inside a string
//! is a string modification, and one whose whole change sits inside a comment
//! is a comment modification. A span that is only partly inside one of those
//! is neither. A span that widens to the same kind of change at
//! the same place as one already kept is counted on that change.
//! When every span classifies and the changes do not cover the same bytes, the
//! line is those changes. Anything else on two different lines is one
//! modification.

#![cfg_attr(not(test), allow(dead_code))]

use crate::change::{
    disambiguate_line, Change, ChangeList, CommentModified, ConstantChanged, ExpressionChanged,
    IdentifierRenamed, ImportMoved, LineModified, Scope, StringModified, WhitespaceAdded,
    WhitespaceRemoved,
};
use crate::dialect::{Dialect, ImportPath};
use crate::diff::import_line::import_bounds;

use super::{find_changed_spans, Edge, Span, WidenContext};

/// The changes for the changed spans on one line.
///
/// `scope` names that line in the old file. `new_line_number` is that line in
/// the new file. The list is empty when the two texts are the same. A span that
/// widens to a change already kept is counted on that change. Spans that do
/// not all classify, and changes that cover the same bytes, are one modified
/// line.
pub(crate) fn classify_spans(
    original_text: &str,
    new_text: &str,
    scope: &Scope,
    new_line_number: usize,
) -> ChangeList {
    if original_text == new_text {
        return ChangeList::new();
    }
    let spans = find_spans(original_text, new_text, scope);
    let mut changes = ChangeList::new();
    for span in &spans {
        if let Some(change) = classify_span(span, scope, new_line_number) {
            if let Some(index) = find_duplicate(&changes, change.as_ref()) {
                changes.get_mut(index).increment_spans();
            } else {
                changes.add_record(change);
            }
        }
    }
    if all_spans_classified(&changes, &spans) && !overlaps(&changes) {
        disambiguate_line(&mut changes, scope.start(), original_text);
        changes
    } else {
        modified_line(original_text, new_text, scope, new_line_number)
    }
}

/// The changed spans on one line.
///
/// Each span is marked when either side lies inside a string or a comment.
/// A file with no dialect leaves those marks unset.
fn find_spans<'a>(original_text: &'a str, new_text: &'a str, scope: &Scope) -> Vec<Span<'a>> {
    let mut spans = find_changed_spans(original_text, new_text);
    if let Some(dialect) = scope.dialect() {
        for span in &mut spans {
            mark_string_and_comment(dialect, span);
        }
    }
    spans
}

/// Whether every changed span was classified.
fn all_spans_classified(changes: &ChangeList, spans: &[Span<'_>]) -> bool {
    classified_spans(changes) == spans.len()
}

/// How many spans the changes classified.
///
/// Each change counts the spans that widened to it, including the one kept.
fn classified_spans(changes: &ChangeList) -> usize {
    changes.into_iter().map(|change| change.spans()).sum()
}

/// The whole new line, recorded as one modification.
fn modified_line(
    original_text: &str,
    new_text: &str,
    scope: &Scope,
    new_line_number: usize,
) -> ChangeList {
    let path = scope.path();
    let mut changes = ChangeList::new();
    changes.add(LineModified::new(
        Scope::file(path),
        scope.start(),
        new_line_number,
        new_text.to_string(),
        crate::diff::full_line_comment(path, original_text)
            && crate::diff::full_line_comment(path, new_text),
        crate::diff::margin_whitespace(path, original_text, new_text),
    ));
    changes
}

/// The change for one changed span.
///
/// A span with no dialect does not classify. A blank run is tried first. An
/// import path is tried before the remaining kinds, so a name inside that
/// path is the path. A string or a comment is tried after a name, so a name
/// inside one of those is that string or comment. Otherwise each kind is
/// tried in order. `None` means the span is not that kind. A span that
/// matches none of them does not classify.
fn classify_span(
    span: &Span<'_>,
    scope: &Scope,
    new_line_number: usize,
) -> Option<Box<dyn Change>> {
    if scope.dialect().is_none() {
        return None;
    }
    let classifiers = [
        try_whitespace,
        try_import,
        try_integer,
        try_boolean,
        try_identifier,
        try_string,
        try_comment,
        try_expression,
    ];
    for change in classifiers {
        if let Some(record) = change(span, scope, new_line_number) {
            return Some(record);
        }
    }
    None
}

/// Sets whether either side of `span` lies inside a string or a comment.
///
/// An empty side is neither. The flags stay set when one side is inside and
/// the other is not, so an insertion into a string is still inside one.
fn mark_string_and_comment(dialect: &Dialect, span: &mut Span<'_>) {
    let original_end = span.range().end;
    span.in_string = super::span_in_string(
        dialect,
        span.original_line,
        span.original_start,
        original_end,
    );
    span.in_comment = super::span_in_comment(
        dialect,
        span.original_line,
        span.original_start,
        original_end,
    );
    let Some(text) = span.updated_text else {
        return;
    };
    let updated_end = span.updated_start + text.len();
    span.in_string = span.in_string
        || super::span_in_string(dialect, span.updated_line, span.updated_start, updated_end);
    span.in_comment = span.in_comment
        || super::span_in_comment(dialect, span.updated_line, span.updated_start, updated_end);
}

/// Spaces or tabs inserted or deleted on one span.
///
/// One side is empty. The other side is a run of spaces and tabs. The run
/// does not grow: a blank that is the same on both lines is not part of the
/// change. A replacement, including spaces exchanged for tabs, is not this
/// change. A span inside a string or a comment is not this change. `None`
/// means the span is not that run.
fn try_whitespace(
    span: &Span<'_>,
    scope: &Scope,
    new_line_number: usize,
) -> Option<Box<dyn Change>> {
    if span.in_string || span.in_comment {
        return None;
    }
    let original = span.original_text?;
    let updated = span.updated_text?;
    let start = characters_before(span.original_line, span.original_start)?;
    if original.is_empty() {
        return added_blanks(span, scope, new_line_number, start, updated);
    }
    if updated.is_empty() {
        return removed_blanks(span, scope, new_line_number, start, original);
    }
    None
}

/// An insertion of `text` when every character is a space or a tab.
fn added_blanks(
    span: &Span<'_>,
    scope: &Scope,
    new_line_number: usize,
    start: usize,
    text: &str,
) -> Option<Box<dyn Change>> {
    blank_run(span.updated_line, span.updated_start, text)?;
    Some(Box::new(WhitespaceAdded::new(
        scope.clone(),
        new_line_number,
        start,
        text.to_string(),
    )))
}

/// A deletion of `text` when every character is a space or a tab.
fn removed_blanks(
    span: &Span<'_>,
    scope: &Scope,
    new_line_number: usize,
    start: usize,
    text: &str,
) -> Option<Box<dyn Change>> {
    blank_run(span.original_line, span.original_start, text)?;
    Some(Box::new(WhitespaceRemoved::new(
        scope.clone(),
        new_line_number,
        start,
        text.chars().count(),
    )))
}

/// The span of `text` when every character is a space or a tab.
///
/// `None` means a character in the run is not a space or a tab. The run does
/// not grow into a blank beside it.
fn blank_run(line: &str, start: usize, text: &str) -> Option<()> {
    let end = start.checked_add(text.len())?;
    super::widen(&Span::simple(line, start..end), blank_in_the_seed)?;
    Some(())
}

/// Whether `character` is a space or a tab already inside the seed.
fn blank_in_the_seed(character: char, context: &WidenContext) -> bool {
    super::whitespace::is_ascii_blank(character) && seed_holds(character, context)
}

/// Whether `character` is one the seed already holds.
fn seed_holds(character: char, context: &WidenContext) -> bool {
    let Some(at) = character_at(character, context) else {
        return false;
    };
    at >= context.seed.start && at < context.seed.end
}

/// The byte index of `character` on the edge being read.
fn character_at(character: char, context: &WidenContext) -> Option<usize> {
    match context.edge {
        Edge::Start => context.span.start.checked_sub(character.len_utf8()),
        Edge::End => Some(context.span.end),
    }
}

/// How many characters of `line` come before byte `at`.
fn characters_before(line: &str, at: usize) -> Option<usize> {
    Some(line.get(..at)?.chars().count())
}

/// An import path that moved on one span.
///
/// The span widens to the import path on each line, and the paths differ. A
/// changed name inside that path widens with it. The path is the text after a
/// keyword, a Python module, the text inside quotes or brackets, or the
/// string after JavaScript `from`. A span inside a comment is not this
/// change. A span inside a string is not this change when the dialect writes
/// the path outside a string. `None` means this span is not that path. The
/// record stores where the path starts on the old line.
fn try_import(span: &Span<'_>, scope: &Scope, new_line_number: usize) -> Option<Box<dyn Change>> {
    let dialect = scope.dialect()?;
    if span.in_comment {
        return None;
    }
    if span.in_string && !import_path_can_be_in_a_string(dialect) {
        return None;
    }
    let widened = super::widen(span, |character, context| {
        is_import_path_character(dialect, character, context)
    })?;
    let original_path = widened.original_text?;
    let updated_path = widened.updated_text?;
    if original_path == updated_path {
        return None;
    }
    if !is_the_import_path(
        dialect,
        widened.original_line,
        widened.original_start,
        original_path,
    ) {
        return None;
    }
    if !is_the_import_path(
        dialect,
        widened.updated_line,
        widened.updated_start,
        updated_path,
    ) {
        return None;
    }
    Some(Box::new(
        ImportMoved::new(
            scope.clone(),
            new_line_number,
            original_path.to_string(),
            updated_path.to_string(),
        )
        .starting_at(widened.original_start),
    ))
}

/// Whether this dialect can write its import path inside a string.
///
/// A quoted Go or C path, and the string after JavaScript `from`, sit inside
/// a string. The path after a keyword and a Python module do not. An
/// angle-bracket path is not a string.
fn import_path_can_be_in_a_string(dialect: &Dialect) -> bool {
    matches!(
        dialect.import_path,
        ImportPath::Delimited | ImportPath::AfterFrom
    )
}

/// Whether `character` sits inside the import path on this line.
fn is_import_path_character(
    dialect: &Dialect,
    character: char,
    context: &WidenContext<'_>,
) -> bool {
    let Some(at) = character_offset(character, context) else {
        return false;
    };
    let Some((start, end)) = import_bounds(dialect, context.line) else {
        return false;
    };
    at >= start && at < end
}

/// The byte index of `character` on the edge being read.
fn character_offset(character: char, context: &WidenContext<'_>) -> Option<usize> {
    match context.edge {
        Edge::Start => context.span.start.checked_sub(character.len_utf8()),
        Edge::End => Some(context.span.end),
    }
}

/// Whether `path` at `start` is the import path on `line`.
fn is_the_import_path(dialect: &Dialect, line: &str, start: usize, path: &str) -> bool {
    import_bounds(dialect, line)
        .is_some_and(|(path_start, path_end)| start == path_start && path_end == start + path.len())
}

/// An integer replacing an integer on one span.
///
/// A span inside a string or a comment is not this change. `None` means this
/// span is not that integer. The constant records where the span starts so a
/// repeated value can name its characters.
fn try_integer(span: &Span<'_>, scope: &Scope, new_line_number: usize) -> Option<Box<dyn Change>> {
    if span.in_string || span.in_comment {
        return None;
    }
    let widened = super::widen(span, |character, context| {
        is_integer_character(context.line, character, &context.span, context.edge)
    })?;
    let original_value = widened.original_text?;
    let updated_value = widened.updated_text?;
    if !super::constant::is_integer(original_value) || !super::constant::is_integer(updated_value) {
        return None;
    }
    Some(Box::new(
        ConstantChanged::new(
            scope.clone(),
            new_line_number,
            original_value.to_string(),
            updated_value.to_string(),
        )
        .at(widened.original_start),
    ))
}

/// A boolean constant replacing a boolean constant on one span.
///
/// A span inside a string or a comment is not this change. `None` means this
/// span is not that boolean. A boolean is a whole name the dialect lists.
fn try_boolean(span: &Span<'_>, scope: &Scope, new_line_number: usize) -> Option<Box<dyn Change>> {
    if span.in_string || span.in_comment {
        return None;
    }
    let dialect = scope.dialect()?;
    let widened = super::widen(span, super::name_acceptor(&dialect.identifier_characters))?;
    let original = widened.original_text?;
    let updated = widened.updated_text?;
    let keywords = dialect.boolean_constants;
    if !keywords.contains(&original) {
        return None;
    }
    if !keywords.contains(&updated) {
        return None;
    }
    Some(Box::new(
        ConstantChanged::new(
            scope.clone(),
            new_line_number,
            original.to_string(),
            updated.to_string(),
        )
        .at(widened.original_start),
    ))
}

/// A renamed identifier on one span.
///
/// The span widens to a whole name on each side, and the names differ. A span
/// inside a string or a comment is not this change. `None` means this span is
/// not that identifier.
fn try_identifier(
    span: &Span<'_>,
    scope: &Scope,
    new_line_number: usize,
) -> Option<Box<dyn Change>> {
    if span.in_string || span.in_comment {
        return None;
    }
    let characters = &scope.dialect()?.identifier_characters;
    let widened = super::widen(span, super::name_acceptor(characters))?;
    let original_name = widened.original_text?;
    let updated_name = widened.updated_text?;
    if original_name == updated_name {
        return None;
    }
    Some(Box::new(IdentifierRenamed::new(
        scope.clone(),
        new_line_number,
        original_name.to_string(),
        updated_name.to_string(),
        widened.original_start,
    )))
}

/// Where one side of a span sits.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Inside {
    String,
    Comment,
    Outside,
    Empty,
}

/// Text replaced inside a string on one span.
///
/// Each side that has text lies wholly inside a string. An empty side is an
/// insertion or a deletion inside that string. A span that is only partly
/// inside a string, or that also lies in a comment, is not this change.
/// `None` means this span is not that text. The record stores the text from
/// within the line.
fn try_string(span: &Span<'_>, scope: &Scope, new_line_number: usize) -> Option<Box<dyn Change>> {
    if !span.in_string {
        return None;
    }
    let (original_text, updated_text) = inside_text(span, scope, Inside::String)?;
    Some(Box::new(
        StringModified::new(
            scope.clone(),
            new_line_number,
            original_text.to_string(),
            updated_text.to_string(),
        )
        .at(span.original_start),
    ))
}

/// Text replaced inside a comment on one span.
///
/// Each side that has text lies wholly inside a comment. An empty side is an
/// insertion or a deletion inside that comment. A span that is only partly
/// inside a comment, or that also lies in a string, is not this change.
/// `None` means this span is not that text. The record stores the text from
/// within the line.
fn try_comment(span: &Span<'_>, scope: &Scope, new_line_number: usize) -> Option<Box<dyn Change>> {
    if !span.in_comment {
        return None;
    }
    let (original_text, updated_text) = inside_text(span, scope, Inside::Comment)?;
    Some(Box::new(
        CommentModified::new(
            scope.clone(),
            new_line_number,
            original_text.to_string(),
            updated_text.to_string(),
        )
        .at(span.original_start),
    ))
}

/// The two sides of `span` when the whole change sits inside `wanted`.
///
/// An empty side does not place the change outside. A side with text has to
/// lie wholly inside `wanted`. Text that is the same on both sides is not a
/// change.
fn inside_text<'a>(span: &Span<'a>, scope: &Scope, wanted: Inside) -> Option<(&'a str, &'a str)> {
    let dialect = scope.dialect()?;
    let original_text = span.original_text?;
    let updated_text = span.updated_text?;
    if original_text == updated_text {
        return None;
    }
    let original_end = span.original_start + original_text.len();
    let updated_end = span.updated_start + updated_text.len();
    let original_side = inside_side(
        dialect,
        span.original_line,
        span.original_start,
        original_end,
    );
    let updated_side = inside_side(dialect, span.updated_line, span.updated_start, updated_end);
    if wholly_inside(original_side, updated_side, wanted) {
        Some((original_text, updated_text))
    } else {
        None
    }
}

/// Whether both sides sit inside `wanted`.
///
/// An empty side is allowed. At least one side has text inside `wanted`.
fn wholly_inside(original: Inside, updated: Inside, wanted: Inside) -> bool {
    let inside = match wanted {
        Inside::String => side_is(original, Inside::String) && side_is(updated, Inside::String),
        Inside::Comment => side_is(original, Inside::Comment) && side_is(updated, Inside::Comment),
        Inside::Outside | Inside::Empty => false,
    };
    inside && !matches!((original, updated), (Inside::Empty, Inside::Empty))
}

/// Whether `side` is `wanted` or has no text.
fn side_is(side: Inside, wanted: Inside) -> bool {
    match (side, wanted) {
        (Inside::Empty, _) => true,
        (Inside::String, Inside::String) => true,
        (Inside::Comment, Inside::Comment) => true,
        _ => false,
    }
}

/// Where `line[start..end]` sits.
///
/// An empty range is neither a string nor a comment. The range has to lie
/// wholly inside one of those. A range that crosses a delimiter is outside.
fn inside_side(dialect: &Dialect, line: &str, start: usize, end: usize) -> Inside {
    if start == end {
        return Inside::Empty;
    }
    if super::span_in_string(dialect, line, start, end) {
        return Inside::String;
    }
    if super::span_in_comment(dialect, line, start, end) {
        return Inside::Comment;
    }
    Inside::Outside
}

/// An expression replacing an expression on one span.
///
/// The acceptor is built with the dialect, then the span widens through it.
/// The record keeps the widened text. A span inside a string or a comment is
/// not this change. `None` means the span does not widen, or both sides are
/// the same text. The record stores where the old text starts so a repeated
/// copy can name its characters.
fn try_expression(
    span: &Span<'_>,
    scope: &Scope,
    new_line_number: usize,
) -> Option<Box<dyn Change>> {
    if span.in_string || span.in_comment {
        return None;
    }
    let dialect = scope.dialect()?;
    let widened = super::widen(span, super::expressions::expression_acceptor(dialect))?;
    let original_text = widened.original_text?;
    let updated_text = widened.updated_text?;
    if original_text == updated_text {
        return None;
    }
    Some(Box::new(
        ExpressionChanged::new(
            scope.clone(),
            new_line_number,
            original_text.to_string(),
            updated_text.to_string(),
        )
        .at(widened.original_start),
    ))
}

/// A kept change of the same kind at the same place.
///
/// A change that does not record where it starts is not a match.
fn find_duplicate(changes: &ChangeList, change: &dyn Change) -> Option<usize> {
    let place = change.covered().map(|(start, _)| start)?;
    let kind = change.kind();
    changes.into_iter().position(|kept| {
        kept.kind() == kind && kept.covered().is_some_and(|(start, _)| start == place)
    })
}

/// Whether two changes cover the same bytes of the old line.
///
/// A change that does not record where it starts is not compared.
fn overlaps(changes: &ChangeList) -> bool {
    let mut places = Vec::new();
    for change in changes {
        let Some((start, end)) = change.covered() else {
            continue;
        };
        if places
            .iter()
            .any(|&(found_start, found_end)| found_start < end && start < found_end)
        {
            return true;
        }
        places.push((start, end));
    }
    false
}

/// Whether `character` can sit in an integer at `edge`.
fn is_integer_character(
    line: &str,
    character: char,
    grown: &std::ops::Range<usize>,
    edge: Edge,
) -> bool {
    match edge {
        Edge::End => character.is_ascii_digit(),
        Edge::Start => character.is_ascii_digit() || is_leading_minus(line, character, grown),
    }
}

/// Whether this minus starts the number that follows it.
///
/// The number takes one minus. A minus after an identifier character, or
/// after another minus, does not start the number.
fn is_leading_minus(line: &str, character: char, grown: &std::ops::Range<usize>) -> bool {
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
    match line[..minus_at].chars().next_back() {
        None => true,
        Some(before) => !is_identifier_character(before) && before != '-',
    }
}

/// Whether `character` can continue an identifier.
fn is_identifier_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

#[cfg(test)]
mod tests {
    use super::classify_spans;
    use crate::change::{Change, Scope};

    /// The file line, the new line number, the two values, and where the span starts.
    fn constant_changes(
        path: &str,
        old: usize,
        new_line: usize,
        old_text: &str,
        new_text: &str,
    ) -> Vec<(String, usize, String, String, usize)> {
        let found = classify_spans(old_text, new_text, &Scope::line(path, old), new_line);
        let mut values = Vec::new();
        for change in &found {
            assert_eq!(change.kind(), "constant-changed");
            let (old_value, new_value) = change.replaced_text().expect("constant text");
            let (_, new_line_no) = change.line_edit().expect("line").position();
            let (start, _) = change.covered().expect("place");
            values.push((
                change.scope().as_str().to_string(),
                new_line_no,
                old_value.to_string(),
                new_value.to_string(),
                start,
            ));
        }
        values
    }

    #[test]
    fn digits_widen_to_an_integer() {
        assert_eq!(
            constant_changes("src/main.rs", 2, 3, "let n = 12;", "let n = 13;"),
            vec![(
                "src/main.rs:2".to_string(),
                3,
                "12".to_string(),
                "13".to_string(),
                8
            )]
        );
        assert_eq!(
            constant_changes("src/main.rs", 5, 8, "let n = 9;", "let n = 10;"),
            vec![(
                "src/main.rs:5".to_string(),
                8,
                "9".to_string(),
                "10".to_string(),
                8
            )]
        );
        assert_eq!(
            constant_changes("src/lib.rs", 4, 4, "let n = 10;", "let n = 9;"),
            vec![(
                "src/lib.rs:4".to_string(),
                4,
                "10".to_string(),
                "9".to_string(),
                8
            )]
        );
        assert_eq!(
            constant_changes("src/main.rs", 1, 6, "let n = -9;", "let n = -10;"),
            vec![(
                "src/main.rs:1".to_string(),
                6,
                "-9".to_string(),
                "-10".to_string(),
                8
            )]
        );
        assert_eq!(
            constant_changes("src/main.rs", 7, 9, "let n = -12;", "let n = -3;"),
            vec![(
                "src/main.rs:7".to_string(),
                9,
                "-12".to_string(),
                "-3".to_string(),
                8
            )]
        );
        assert_eq!(
            constant_changes("src/main.rs", 3, 3, "let n = a-12;", "let n = a-13;"),
            vec![(
                "src/main.rs:3".to_string(),
                3,
                "12".to_string(),
                "13".to_string(),
                10
            )]
        );
        assert_eq!(
            constant_changes("src/main.rs", 11, 12, "let n = --12;", "let n = --13;"),
            vec![(
                "src/main.rs:11".to_string(),
                12,
                "12".to_string(),
                "13".to_string(),
                10
            )]
        );
        assert_eq!(
            constant_changes("src/main.rs", 2, 2, "let n: u32 = 9;", "let n: u32 = 10;"),
            vec![(
                "src/main.rs:2".to_string(),
                2,
                "9".to_string(),
                "10".to_string(),
                13
            )]
        );
        assert_eq!(
            constant_changes(
                "src/main.rs",
                6,
                10,
                "let a = 1; let b = 12;",
                "let a = 1; let b = 13;"
            ),
            vec![(
                "src/main.rs:6".to_string(),
                10,
                "12".to_string(),
                "13".to_string(),
                19
            )]
        );
        assert_eq!(
            constant_changes(
                "src/main.rs",
                4,
                4,
                "let a = 12; let b = 34;",
                "let a = 13; let b = 35;"
            ),
            vec![
                (
                    "src/main.rs:4(8-10)".to_string(),
                    4,
                    "12".to_string(),
                    "13".to_string(),
                    8
                ),
                (
                    "src/main.rs:4(20-22)".to_string(),
                    4,
                    "34".to_string(),
                    "35".to_string(),
                    20
                )
            ]
        );
        assert_eq!(
            constant_changes("src/main.rs", 3, 3, "let n = 1; // 9", "let n = 2; // 9"),
            vec![(
                "src/main.rs:3".to_string(),
                3,
                "1".to_string(),
                "2".to_string(),
                8
            )]
        );
        assert_eq!(
            constant_changes(
                "src/main.rs",
                4,
                4,
                "/* 9 */ let n = 1;",
                "/* 9 */ let n = 2;"
            ),
            vec![(
                "src/main.rs:4".to_string(),
                4,
                "1".to_string(),
                "2".to_string(),
                16
            )]
        );
        assert_eq!(
            constant_changes(
                "src/main.rs",
                5,
                6,
                "let s = \"1\"; let n = 9;",
                "let s = \"1\"; let n = 10;"
            ),
            vec![(
                "src/main.rs:5".to_string(),
                6,
                "9".to_string(),
                "10".to_string(),
                21
            )]
        );
    }

    #[test]
    fn an_integer_grows_from_an_empty_side() {
        assert_eq!(
            constant_changes("src/main.rs", 2, 3, "let n = 12;", "let n = 1;"),
            vec![(
                "src/main.rs:2".to_string(),
                3,
                "12".to_string(),
                "1".to_string(),
                8
            )]
        );
        assert_eq!(
            constant_changes("src/main.rs", 4, 4, "let n = 1;", "let n = 12;"),
            vec![(
                "src/main.rs:4".to_string(),
                4,
                "1".to_string(),
                "12".to_string(),
                8
            )]
        );
        assert_eq!(
            constant_changes("src/main.rs", 5, 6, "let n = 12;", "let n = 2;"),
            vec![(
                "src/main.rs:5".to_string(),
                6,
                "12".to_string(),
                "2".to_string(),
                8
            )]
        );
        assert_eq!(
            constant_changes("src/main.rs", 7, 7, "let n = 2;", "let n = 12;"),
            vec![(
                "src/main.rs:7".to_string(),
                7,
                "2".to_string(),
                "12".to_string(),
                8
            )]
        );
        assert_eq!(
            constant_changes("src/main.rs", 8, 9, "let n = 100;", "let n = 10;"),
            vec![(
                "src/main.rs:8".to_string(),
                9,
                "100".to_string(),
                "10".to_string(),
                8
            )]
        );
        assert_eq!(
            constant_changes("src/main.rs", 1, 1, "let n = 10;", "let n = 100;"),
            vec![(
                "src/main.rs:1".to_string(),
                1,
                "10".to_string(),
                "100".to_string(),
                8
            )]
        );
        assert_eq!(
            constant_changes("src/main.rs", 3, 4, "let n = -12;", "let n = -1;"),
            vec![(
                "src/main.rs:3".to_string(),
                4,
                "-12".to_string(),
                "-1".to_string(),
                8
            )]
        );
        assert_eq!(
            constant_changes("src/main.rs", 6, 6, "let n = -1;", "let n = -12;"),
            vec![(
                "src/main.rs:6".to_string(),
                6,
                "-1".to_string(),
                "-12".to_string(),
                8
            )]
        );
        assert_eq!(
            constant_changes("src/main.rs", 9, 10, "let n = -12;", "let n = -2;"),
            vec![(
                "src/main.rs:9".to_string(),
                10,
                "-12".to_string(),
                "-2".to_string(),
                8
            )]
        );
        assert_eq!(
            constant_changes("src/main.rs", 2, 2, "let n = -2;", "let n = -12;"),
            vec![(
                "src/main.rs:2".to_string(),
                2,
                "-2".to_string(),
                "-12".to_string(),
                8
            )]
        );
        assert_eq!(
            constant_changes("src/main.rs", 4, 5, "let n = 12;", "let n = -12;"),
            vec![(
                "src/main.rs:4".to_string(),
                5,
                "12".to_string(),
                "-12".to_string(),
                8
            )]
        );
        assert_eq!(
            constant_changes("src/main.rs", 7, 8, "let n = -12;", "let n = 12;"),
            vec![(
                "src/main.rs:7".to_string(),
                8,
                "-12".to_string(),
                "12".to_string(),
                8
            )]
        );
        assert_eq!(
            constant_changes(
                "src/main.rs",
                3,
                3,
                "let a = 12; let b = 5;",
                "let a = 1; let b = 5;"
            ),
            vec![(
                "src/main.rs:3".to_string(),
                3,
                "12".to_string(),
                "1".to_string(),
                8
            )]
        );
        assert_eq!(
            constant_changes(
                "src/main.rs",
                6,
                7,
                "let a = 5; let b = 12;",
                "let a = 5; let b = 1;"
            ),
            vec![(
                "src/main.rs:6".to_string(),
                7,
                "12".to_string(),
                "1".to_string(),
                19
            )]
        );
        assert_eq!(
            constant_changes(
                "src/main.rs",
                4,
                4,
                "let a = 12; let b = 34;",
                "let a = 1; let b = 3;"
            ),
            vec![
                (
                    "src/main.rs:4(8-10)".to_string(),
                    4,
                    "12".to_string(),
                    "1".to_string(),
                    8
                ),
                (
                    "src/main.rs:4(20-22)".to_string(),
                    4,
                    "34".to_string(),
                    "3".to_string(),
                    20
                )
            ]
        );
    }

    /// The file, the old line, the new line, and the new text of one modified line.
    fn whole_line(
        path: &str,
        old: usize,
        new_line: usize,
        old_text: &str,
        new_text: &str,
    ) -> (String, usize, usize, String) {
        let found = classify_spans(old_text, new_text, &Scope::line(path, old), new_line);
        assert_eq!(found.len(), 1);
        let change = &found[0];
        assert_eq!(change.kind(), "line-modified");
        let edit = change.line_edit().expect("line");
        assert!(!edit.is_comment());
        assert!(!edit.is_whitespace());
        let (old_line, new_line_no) = edit.position();
        (
            change.scope().as_str().to_string(),
            old_line,
            new_line_no,
            edit.text().expect("text").to_string(),
        )
    }

    /// The kind, scope, and the two texts of each change on one line.
    fn inside_changes(
        path: &str,
        old: usize,
        new_line: usize,
        original_line: &str,
        updated_line: &str,
    ) -> Vec<(String, String, String, String)> {
        let found = classify_spans(
            original_line,
            updated_line,
            &Scope::line(path, old),
            new_line,
        );
        (&found)
            .into_iter()
            .map(|change| {
                let (original_text, updated_text) = change.replaced_text().unwrap_or(("", ""));
                (
                    change.kind().to_string(),
                    change.scope().as_str().to_string(),
                    original_text.to_string(),
                    updated_text.to_string(),
                )
            })
            .collect()
    }

    #[test]
    fn booleans_widen_to_a_constant() {
        assert_eq!(
            constant_changes("src/main.rs", 2, 3, "let n = true;", "let n = false;"),
            vec![(
                "src/main.rs:2".to_string(),
                3,
                "true".to_string(),
                "false".to_string(),
                8
            )]
        );
        assert_eq!(
            constant_changes("src/main.rs", 5, 8, "let n = false;", "let n = true;"),
            vec![(
                "src/main.rs:5".to_string(),
                8,
                "false".to_string(),
                "true".to_string(),
                8
            )]
        );
        assert_eq!(
            constant_changes("calc.py", 4, 4, "n = True", "n = False"),
            vec![(
                "calc.py:4".to_string(),
                4,
                "True".to_string(),
                "False".to_string(),
                4
            )]
        );
        assert_eq!(
            constant_changes("calc.py", 6, 7, "n = False", "n = True"),
            vec![(
                "calc.py:6".to_string(),
                7,
                "False".to_string(),
                "True".to_string(),
                4
            )]
        );
        assert_eq!(
            constant_changes("src/main.js", 1, 1, "const n = true;", "const n = false;"),
            vec![(
                "src/main.js:1".to_string(),
                1,
                "true".to_string(),
                "false".to_string(),
                10
            )]
        );
        assert_eq!(
            constant_changes("src/main.go", 3, 3, "ok := true", "ok := false"),
            vec![(
                "src/main.go:3".to_string(),
                3,
                "true".to_string(),
                "false".to_string(),
                6
            )]
        );
        assert_eq!(
            constant_changes("src/main.rs", 1, 1, "true;", "false;"),
            vec![(
                "src/main.rs:1".to_string(),
                1,
                "true".to_string(),
                "false".to_string(),
                0
            )]
        );
        assert_eq!(
            constant_changes("src/main.rs", 9, 9, "let n = 2true;", "let n = 2false;"),
            vec![(
                "src/main.rs:9".to_string(),
                9,
                "true".to_string(),
                "false".to_string(),
                9
            )]
        );
        assert_eq!(
            constant_changes("src/main.rs", 9, 9, "let n = a-true;", "let n = a-false;"),
            vec![(
                "src/main.rs:9".to_string(),
                9,
                "true".to_string(),
                "false".to_string(),
                10
            )]
        );
        assert_eq!(
            constant_changes(
                "src/main.rs",
                6,
                10,
                "let a = true; let b = true;",
                "let a = true; let b = false;"
            ),
            vec![(
                "src/main.rs:6(22-26)".to_string(),
                10,
                "true".to_string(),
                "false".to_string(),
                22
            )]
        );
        assert_eq!(
            constant_changes(
                "src/main.rs",
                4,
                4,
                "let a = true; let b = false;",
                "let a = false; let b = true;"
            ),
            vec![
                (
                    "src/main.rs:4(8-12)".to_string(),
                    4,
                    "true".to_string(),
                    "false".to_string(),
                    8
                ),
                (
                    "src/main.rs:4(22-27)".to_string(),
                    4,
                    "false".to_string(),
                    "true".to_string(),
                    22
                )
            ]
        );
        assert_eq!(
            constant_changes(
                "src/main.rs",
                2,
                2,
                "let s = \"true\"; let n = true;",
                "let s = \"true\"; let n = false;"
            ),
            vec![(
                "src/main.rs:2(24-28)".to_string(),
                2,
                "true".to_string(),
                "false".to_string(),
                24
            )]
        );
        assert_eq!(
            constant_changes(
                "src/main.rs",
                8,
                8,
                "/* true */ let n = true;",
                "/* true */ let n = false;"
            ),
            vec![(
                "src/main.rs:8(19-23)".to_string(),
                8,
                "true".to_string(),
                "false".to_string(),
                19
            )]
        );
        assert_eq!(
            constant_changes(
                "src/main.rs",
                3,
                5,
                "let n = 1; let b = true;",
                "let n = 2; let b = false;"
            ),
            vec![
                (
                    "src/main.rs:3(8-9)".to_string(),
                    5,
                    "1".to_string(),
                    "2".to_string(),
                    8
                ),
                (
                    "src/main.rs:3(19-23)".to_string(),
                    5,
                    "true".to_string(),
                    "false".to_string(),
                    19
                )
            ]
        );
    }

    #[test]
    fn identical_lines_return_nothing() {
        assert_eq!(
            constant_changes("src/main.rs", 1, 2, "let n = 12;", "let n = 12;"),
            vec![]
        );
        assert_eq!(
            constant_changes("src/main.rs", 1, 2, "let n = true;", "let n = true;"),
            vec![]
        );
    }

    #[test]
    fn an_unclassified_line_is_modified() {
        assert_eq!(
            whole_line("src/main.rs", 3, 4, "let n = foo + 1;", "let n = bar - 1;"),
            ("src/main.rs".into(), 3, 4, "let n = bar - 1;".into())
        );
        assert_eq!(
            whole_line("notes.txt", 1, 1, "n = true", "n = false"),
            ("notes.txt".into(), 1, 1, "n = false".into())
        );
        assert_eq!(
            whole_line("notes.txt", 2, 3, "n = 12", "n = 13"),
            ("notes.txt".into(), 2, 3, "n = 13".into())
        );
        assert_eq!(
            whole_line("src/main.rs", 6, 6, "let n = ;", "let n = true;"),
            ("src/main.rs".into(), 6, 6, "let n = true;".into())
        );
        assert_eq!(
            whole_line("src/main.rs", 7, 8, "let n = true;", "let n = ;"),
            ("src/main.rs".into(), 7, 8, "let n = ;".into())
        );
    }

    #[test]
    fn a_span_inside_a_line_comment_is_a_comment() {
        assert_eq!(
            inside_changes("src/main.rs", 5, 6, "// 9", "// 10"),
            vec![(
                "comment-modified".into(),
                "src/main.rs:5".into(),
                "9".into(),
                "10".into()
            )]
        );
        assert_eq!(
            inside_changes("calc.py", 7, 7, "# 1", "# 2"),
            vec![(
                "comment-modified".into(),
                "calc.py:7".into(),
                "1".into(),
                "2".into()
            )]
        );
    }

    #[test]
    fn a_boolean_inside_a_line_comment_is_a_comment() {
        assert_eq!(
            inside_changes("src/main.rs", 3, 4, "// true", "// false"),
            vec![(
                "comment-modified".into(),
                "src/main.rs:3".into(),
                "tru".into(),
                "fals".into()
            )]
        );
        assert_eq!(
            inside_changes("calc.py", 2, 2, "# True", "# False"),
            vec![(
                "comment-modified".into(),
                "calc.py:2".into(),
                "Tru".into(),
                "Fals".into()
            )]
        );
    }

    #[test]
    fn classify_spans_lists_each_place() {
        let found = classify_spans(
            "let a = 101; let b = 5;",
            "let a = 202; let b = 6;",
            &Scope::line("src/main.rs", 8),
            9,
        );
        assert_eq!(found.len(), 2);
        let first = &found[0];
        assert_eq!(first.kind(), "constant-changed");
        assert_eq!(first.replaced_text(), Some(("101", "202")));
        assert_eq!(first.covered(), Some((8, 11)));
        assert_eq!(first.scope().as_str(), "src/main.rs:8(8-11)");
        assert_eq!(first.spans(), 2);
        let second = &found[1];
        assert_eq!(second.kind(), "constant-changed");
        assert_eq!(second.scope().as_str(), "src/main.rs:8(21-22)");
        assert_eq!(second.replaced_text(), Some(("5", "6")));
        assert_eq!(second.covered(), Some((21, 22)));
        assert_eq!(second.spans(), 1);
    }

    #[test]
    fn classify_spans_lists_an_integer() {
        let found = classify_spans(
            "let n = 12;",
            "let n = 13;",
            &Scope::line("src/main.rs", 2),
            3,
        );
        assert_eq!(found.len(), 1);
        let change = &found[0];
        assert_eq!(change.kind(), "constant-changed");
        assert_eq!(change.scope().as_str(), "src/main.rs:2");
        assert_eq!(change.line_edit().expect("line").position(), (2, 3));
        assert_eq!(change.replaced_text(), Some(("12", "13")));
        assert_eq!(change.covered(), Some((8, 10)));
        assert_eq!(change.spans(), 1);
    }

    #[test]
    fn classify_spans_lists_one_modified_line_for_a_mix() {
        let found = classify_spans(
            "let n = 12 + x;",
            "let n = 13 - x;",
            &Scope::line("src/main.rs", 4),
            5,
        );
        assert_eq!(found.len(), 1);
        let change = &found[0];
        assert_eq!(change.kind(), "line-modified");
        assert_eq!(change.scope().as_str(), "src/main.rs");
        let edit = change.line_edit().expect("line");
        assert_eq!(edit.position(), (4, 5));
        assert_eq!(edit.text(), Some("let n = 13 - x;"));
        assert!(!edit.is_comment());
        assert!(!edit.is_whitespace());
    }

    #[test]
    fn classify_spans_keeps_one_repeated_change() {
        let found = classify_spans(
            "let n = 101;",
            "let n = 202;",
            &Scope::line("src/main.rs", 8),
            9,
        );
        assert_eq!(found.len(), 1);
        let change = &found[0];
        assert_eq!(change.kind(), "constant-changed");
        assert_eq!(change.scope().as_str(), "src/main.rs:8");
        assert_eq!(change.line_edit().expect("line").position(), (8, 9));
        assert_eq!(change.replaced_text(), Some(("101", "202")));
        assert_eq!(change.covered(), Some((8, 11)));
        assert_eq!(change.spans(), 2);
        let mut details = String::new();
        change.write_details(&mut details);
        assert!(!details.contains("spans"));
    }

    #[test]
    fn classify_spans_lists_a_boolean() {
        let found = classify_spans(
            "let n = true;",
            "let n = false;",
            &Scope::line("src/main.rs", 2),
            3,
        );
        assert_eq!(found.len(), 1);
        let change = &found[0];
        assert_eq!(change.kind(), "constant-changed");
        assert_eq!(change.scope().as_str(), "src/main.rs:2");
        assert_eq!(change.line_edit().expect("line").position(), (2, 3));
        assert_eq!(change.replaced_text(), Some(("true", "false")));
        assert_eq!(change.covered(), Some((8, 12)));
        assert_eq!(change.spans(), 1);
        let mut details = String::new();
        change.write_details(&mut details);
        assert!(!details.contains("spans"));
    }

    /// The file line, the new line number, the two names, and where the span starts.
    fn identifier_changes(
        path: &str,
        old: usize,
        new_line: usize,
        old_text: &str,
        new_text: &str,
    ) -> Vec<(String, usize, String, String, usize)> {
        let found = classify_spans(old_text, new_text, &Scope::line(path, old), new_line);
        let mut values = Vec::new();
        for change in &found {
            assert_eq!(change.kind(), "identifier-renamed");
            let (original_name, updated_name) = change.replaced_text().expect("identifier");
            let (_, new_line_no) = change.line_edit().expect("line").position();
            let (start, _) = change.covered().expect("span");
            values.push((
                change.scope().as_str().to_string(),
                new_line_no,
                original_name.to_string(),
                updated_name.to_string(),
                start,
            ));
        }
        values
    }

    #[test]
    fn names_widen_to_an_identifier() {
        assert_eq!(
            identifier_changes("src/main.rs", 2, 3, "let n = foo;", "let n = bar;"),
            vec![(
                "src/main.rs:2".to_string(),
                3,
                "foo".to_string(),
                "bar".to_string(),
                8
            )]
        );
        assert_eq!(
            identifier_changes("src/main.rs", 5, 8, "let n = bar;", "let n = foo;"),
            vec![(
                "src/main.rs:5".to_string(),
                8,
                "bar".to_string(),
                "foo".to_string(),
                8
            )]
        );
        assert_eq!(
            identifier_changes("src/main.rs", 1, 1, "let n = cat;", "let n = mouse;"),
            vec![(
                "src/main.rs:1".to_string(),
                1,
                "cat".to_string(),
                "mouse".to_string(),
                8
            )]
        );
        assert_eq!(
            identifier_changes("src/main.rs", 4, 6, "let n = a;", "let n = longer;"),
            vec![(
                "src/main.rs:4".to_string(),
                6,
                "a".to_string(),
                "longer".to_string(),
                8
            )]
        );
        assert_eq!(
            identifier_changes("src/main.rs", 2, 2, "let n = foo;", "let n = fox;"),
            vec![(
                "src/main.rs:2".to_string(),
                2,
                "foo".to_string(),
                "fox".to_string(),
                8
            )]
        );
        assert_eq!(
            identifier_changes("src/main.rs", 3, 3, "let n = foo2;", "let n = bar;"),
            vec![(
                "src/main.rs:3".to_string(),
                3,
                "foo2".to_string(),
                "bar".to_string(),
                8
            )]
        );
        assert_eq!(
            identifier_changes("src/main.rs", 7, 9, "let n = 2foo;", "let n = 2bar;"),
            vec![(
                "src/main.rs:7".to_string(),
                9,
                "foo".to_string(),
                "bar".to_string(),
                9
            )]
        );
        assert_eq!(
            identifier_changes("src/main.rs", 9, 9, "let n = a-foo;", "let n = a-bar;"),
            vec![(
                "src/main.rs:9".to_string(),
                9,
                "foo".to_string(),
                "bar".to_string(),
                10
            )]
        );
        assert_eq!(
            identifier_changes("src/main.rs", 1, 1, "let foo = foo;", "let foo = bar;"),
            vec![(
                "src/main.rs:1(10-13)".to_string(),
                1,
                "foo".to_string(),
                "bar".to_string(),
                10
            )]
        );
        assert_eq!(
            identifier_changes("src/main.rs", 4, 4, "foo(foo)", "foo(bar)"),
            vec![(
                "src/main.rs:4(4-7)".to_string(),
                4,
                "foo".to_string(),
                "bar".to_string(),
                4
            )]
        );
        assert_eq!(
            identifier_changes("src/lib.rs", 6, 6, "let n = foo_bar;", "let n = foo_baz;"),
            vec![(
                "src/lib.rs:6".to_string(),
                6,
                "foo_bar".to_string(),
                "foo_baz".to_string(),
                8
            )]
        );
        assert_eq!(
            identifier_changes(
                "src/main.rs",
                2,
                2,
                "let n = true_flag;",
                "let n = false_flag;"
            ),
            vec![(
                "src/main.rs:2".to_string(),
                2,
                "true_flag".to_string(),
                "false_flag".to_string(),
                8
            )]
        );
        assert_eq!(
            identifier_changes("src/main.rs", 3, 3, "let n = true2;", "let n = false2;"),
            vec![(
                "src/main.rs:3".to_string(),
                3,
                "true2".to_string(),
                "false2".to_string(),
                8
            )]
        );
        assert_eq!(
            identifier_changes("src/main.js", 1, 1, "const n = $true;", "const n = $false;"),
            vec![(
                "src/main.js:1".to_string(),
                1,
                "$true".to_string(),
                "$false".to_string(),
                10
            )]
        );
        assert_eq!(
            identifier_changes(
                "src/main.js",
                5,
                5,
                "const $count = 1;",
                "const $total = 1;"
            ),
            vec![(
                "src/main.js:5".to_string(),
                5,
                "$count".to_string(),
                "$total".to_string(),
                6
            )]
        );
        assert_eq!(
            identifier_changes("calc.py", 4, 4, "n = name", "n = title"),
            vec![(
                "calc.py:4".to_string(),
                4,
                "name".to_string(),
                "title".to_string(),
                4
            )]
        );
        assert_eq!(
            identifier_changes("calc.py", 8, 8, "n = true", "n = false"),
            vec![(
                "calc.py:8".to_string(),
                8,
                "true".to_string(),
                "false".to_string(),
                4
            )]
        );
        assert_eq!(
            identifier_changes("src/main.c", 9, 9, "int n = true;", "int n = false;"),
            vec![(
                "src/main.c:9".to_string(),
                9,
                "true".to_string(),
                "false".to_string(),
                8
            )]
        );
        assert_eq!(
            identifier_changes("src/main.go", 3, 3, "n := foo", "n := bar"),
            vec![(
                "src/main.go:3".to_string(),
                3,
                "foo".to_string(),
                "bar".to_string(),
                5
            )]
        );
        assert_eq!(
            identifier_changes("src/main.rs", 1, 1, "foo;", "bar;"),
            vec![(
                "src/main.rs:1".to_string(),
                1,
                "foo".to_string(),
                "bar".to_string(),
                0
            )]
        );
        assert_eq!(
            identifier_changes(
                "src/main.rs",
                6,
                10,
                "let a = foo; let b = bar;",
                "let a = foo; let b = baz;"
            ),
            vec![(
                "src/main.rs:6".to_string(),
                10,
                "bar".to_string(),
                "baz".to_string(),
                21
            )]
        );
        assert_eq!(
            identifier_changes(
                "src/main.rs",
                4,
                4,
                "let a = foo; let b = bar;",
                "let a = fox; let b = baz;"
            ),
            vec![
                (
                    "src/main.rs:4(8-11)".to_string(),
                    4,
                    "foo".to_string(),
                    "fox".to_string(),
                    8
                ),
                (
                    "src/main.rs:4(21-24)".to_string(),
                    4,
                    "bar".to_string(),
                    "baz".to_string(),
                    21
                )
            ]
        );
        assert_eq!(
            identifier_changes(
                "src/main.rs",
                2,
                2,
                "let s = \"foo\"; let n = bar;",
                "let s = \"foo\"; let n = baz;"
            ),
            vec![(
                "src/main.rs:2".to_string(),
                2,
                "bar".to_string(),
                "baz".to_string(),
                23
            )]
        );
        assert_eq!(
            identifier_changes(
                "src/main.rs",
                8,
                8,
                "/* foo */ let n = bar;",
                "/* foo */ let n = baz;"
            ),
            vec![(
                "src/main.rs:8".to_string(),
                8,
                "bar".to_string(),
                "baz".to_string(),
                18
            )]
        );
    }

    #[test]
    fn a_shortened_name_is_an_identifier() {
        assert_eq!(
            identifier_changes("src/main.rs", 2, 3, "let n = something;", "let n = some;"),
            vec![(
                "src/main.rs:2".to_string(),
                3,
                "something".to_string(),
                "some".to_string(),
                8
            )]
        );
        assert_eq!(
            identifier_changes("src/main.rs", 4, 4, "let n = some;", "let n = something;"),
            vec![(
                "src/main.rs:4".to_string(),
                4,
                "some".to_string(),
                "something".to_string(),
                8
            )]
        );
        assert_eq!(
            identifier_changes("src/main.rs", 5, 6, "let n = something;", "let n = thing;"),
            vec![(
                "src/main.rs:5".to_string(),
                6,
                "something".to_string(),
                "thing".to_string(),
                8
            )]
        );
        assert_eq!(
            identifier_changes("src/main.rs", 7, 7, "let n = thing;", "let n = something;"),
            vec![(
                "src/main.rs:7".to_string(),
                7,
                "thing".to_string(),
                "something".to_string(),
                8
            )]
        );
        assert_eq!(
            identifier_changes(
                "src/main.rs",
                1,
                1,
                "let name = something;",
                "let name = some;"
            ),
            vec![(
                "src/main.rs:1".to_string(),
                1,
                "something".to_string(),
                "some".to_string(),
                11
            )]
        );
        assert_eq!(
            identifier_changes(
                "src/main.rs",
                6,
                6,
                "fn fibonacci(n: u32) {",
                "fn fib(n: u32) {"
            ),
            vec![(
                "src/main.rs:6".to_string(),
                6,
                "fibonacci".to_string(),
                "fib".to_string(),
                3
            )]
        );
        assert_eq!(
            identifier_changes("src/main.rs", 7, 7, "let count = 1;", "let count2 = 1;"),
            vec![(
                "src/main.rs:7".to_string(),
                7,
                "count".to_string(),
                "count2".to_string(),
                4
            )]
        );
        assert_eq!(
            identifier_changes("src/main.rs", 4, 4, "let n = false;", "let n = fals;"),
            vec![(
                "src/main.rs:4".to_string(),
                4,
                "false".to_string(),
                "fals".to_string(),
                8
            )]
        );
    }

    #[test]
    fn an_identifier_inside_a_string_or_comment_is_not_a_rename() {
        let found = classify_spans("// foo", "// bar", &Scope::line("src/main.rs", 3), 4);
        assert_eq!(found.len(), 1);
        let change = &found[0];
        assert_eq!(change.kind(), "comment-modified");
        assert_eq!(change.replaced_text(), Some(("foo", "bar")));
        assert_eq!(change.scope().as_str(), "src/main.rs:3");
        assert_eq!(change.line_edit().expect("line").position(), (3, 4));
        assert!(change.is_semantic());
        assert!(!change.line_edit().expect("line").is_comment());
        let mut details = String::new();
        change.write_details(&mut details);
        assert_eq!(
            details,
            "      new: 4\n      originaltext: \"foo\"\n      updatedtext: \"bar\"\n"
        );

        let found = classify_spans(
            "let s = \"foo\";",
            "let s = \"bar\";",
            &Scope::line("src/main.rs", 5),
            5,
        );
        assert_eq!(found.len(), 1);
        let change = &found[0];
        assert_eq!(change.kind(), "string-modified");
        assert_eq!(change.replaced_text(), Some(("foo", "bar")));
        assert_eq!(change.scope().as_str(), "src/main.rs:5");
        assert_eq!(change.line_edit().expect("line").position(), (5, 5));
        assert_eq!(change.covered(), Some((9, 12)));
    }

    #[test]
    fn a_string_or_comment_keeps_the_text_inside_the_line() {
        assert_eq!(
            inside_changes(
                "src/main.rs",
                2,
                2,
                "let s = \"hello foo\";",
                "let s = \"hello bar\";"
            ),
            vec![(
                "string-modified".into(),
                "src/main.rs:2".into(),
                "foo".into(),
                "bar".into()
            )]
        );
        assert_eq!(
            inside_changes("src/main.rs", 3, 4, "let s = \"ab\";", "let s = \"xyz\";"),
            vec![(
                "string-modified".into(),
                "src/main.rs:3".into(),
                "ab".into(),
                "xyz".into()
            )]
        );
        assert_eq!(
            inside_changes("src/main.rs", 4, 4, "let s = \"a b\";", "let s = \"ab\";"),
            vec![(
                "string-modified".into(),
                "src/main.rs:4(10-11)".into(),
                " ".into(),
                "".into()
            )]
        );
        assert_eq!(
            inside_changes("src/main.rs", 8, 8, "/* 12 */", "/* 13 */"),
            vec![(
                "comment-modified".into(),
                "src/main.rs:8".into(),
                "2".into(),
                "3".into()
            )]
        );
        assert_eq!(
            inside_changes("calc.py", 9, 9, "s = '''1'''", "s = '''2'''"),
            vec![(
                "string-modified".into(),
                "calc.py:9".into(),
                "1".into(),
                "2".into()
            )]
        );
        assert_eq!(
            inside_changes("src/main.js", 10, 10, "const s = '12';", "const s = '13';"),
            vec![(
                "string-modified".into(),
                "src/main.js:10".into(),
                "2".into(),
                "3".into()
            )]
        );
        assert_eq!(
            inside_changes("src/main.js", 2, 2, "const s = `foo`;", "const s = `bar`;"),
            vec![(
                "string-modified".into(),
                "src/main.js:2".into(),
                "foo".into(),
                "bar".into()
            )]
        );
        assert_eq!(
            inside_changes(
                "src/main.rs",
                6,
                6,
                "let s = \"foo\" + \"foo\";",
                "let s = \"bar\" + \"foo\";"
            ),
            vec![(
                "string-modified".into(),
                "src/main.rs:6(9-12)".into(),
                "foo".into(),
                "bar".into()
            )]
        );
        assert_eq!(
            inside_changes(
                "src/main.rs",
                4,
                5,
                "let s = \"true\"; let n = true;",
                "let s = \"false\"; let n = false;"
            ),
            vec![
                (
                    "string-modified".into(),
                    "src/main.rs:4(9-12)".into(),
                    "tru".into(),
                    "fals".into()
                ),
                (
                    "constant-changed".into(),
                    "src/main.rs:4(24-28)".into(),
                    "true".into(),
                    "false".into()
                ),
            ]
        );
        assert_eq!(
            inside_changes(
                "src/main.rs",
                7,
                8,
                "let foo = \"foo\";",
                "let bar = \"bar\";"
            ),
            vec![
                (
                    "identifier-renamed".into(),
                    "src/main.rs:7(4-7)".into(),
                    "foo".into(),
                    "bar".into()
                ),
                (
                    "string-modified".into(),
                    "src/main.rs:7(11-14)".into(),
                    "foo".into(),
                    "bar".into()
                ),
            ]
        );
        assert_eq!(
            inside_changes(
                "src/main.rs",
                1,
                2,
                "let foo = 1; // foo",
                "let bar = 1; // bar"
            ),
            vec![
                (
                    "identifier-renamed".into(),
                    "src/main.rs:1(4-7)".into(),
                    "foo".into(),
                    "bar".into()
                ),
                (
                    "comment-modified".into(),
                    "src/main.rs:1(16-19)".into(),
                    "foo".into(),
                    "bar".into()
                ),
            ]
        );
    }

    #[test]
    fn a_change_partly_inside_a_string_or_comment_stays_out() {
        let dropped_quotes =
            inside_changes("src/main.rs", 2, 2, "let s = \"foo\";", "let s = foo;");
        assert!(dropped_quotes
            .iter()
            .all(|(kind, _, _, _)| { kind != "string-modified" && kind != "comment-modified" }));
        assert_eq!(dropped_quotes[0].0, "expression-changed");

        let dropped_marker = inside_changes("src/main.rs", 3, 3, "// foo", "foo");
        assert!(dropped_marker
            .iter()
            .all(|(kind, _, _, _)| { kind != "string-modified" && kind != "comment-modified" }));
        assert_eq!(dropped_marker[0].0, "line-modified");

        let crossed = inside_changes("src/main.rs", 4, 4, "let s = \"ab\";", "let s = cd;");
        assert!(crossed
            .iter()
            .all(|(kind, _, _, _)| { kind != "string-modified" && kind != "comment-modified" }));
        assert_eq!(crossed[0].0, "expression-changed");
    }

    #[test]
    fn an_empty_side_of_the_wrong_kind_is_modified() {
        assert_eq!(
            whole_line("src/main.rs", 2, 2, "let n = 12;", "let n = ;"),
            ("src/main.rs".into(), 2, 2, "let n = ;".into())
        );
        assert_eq!(
            whole_line("src/main.rs", 3, 4, "let n = ;", "let n = 12;"),
            ("src/main.rs".into(), 3, 4, "let n = 12;".into())
        );
    }

    #[test]
    fn an_identifier_beside_another_kind_is_listed() {
        let found = classify_spans(
            "let n = 1 + x;",
            "let n = 2 + y;",
            &Scope::line("src/main.rs", 3),
            5,
        );
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].kind(), "constant-changed");
        assert_eq!(found[0].replaced_text(), Some(("1", "2")));
        assert_eq!(found[0].covered(), Some((8, 9)));
        assert_eq!(found[1].kind(), "identifier-renamed");
        assert_eq!(found[1].replaced_text(), Some(("x", "y")));
        assert_eq!(found[1].covered(), Some((12, 13)));
        assert_eq!(found[1].scope().as_str(), "src/main.rs:3");
        assert_eq!(found[1].line_edit().expect("line").position(), (3, 5));

        let found = classify_spans(
            "let n = true + foo;",
            "let n = false + bar;",
            &Scope::line("src/main.rs", 2),
            3,
        );
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].kind(), "constant-changed");
        assert_eq!(found[0].replaced_text(), Some(("true", "false")));
        assert_eq!(found[0].covered(), Some((8, 12)));
        assert_eq!(found[1].kind(), "identifier-renamed");
        assert_eq!(found[1].replaced_text(), Some(("foo", "bar")));
        assert_eq!(found[1].covered(), Some((15, 18)));
    }

    #[test]
    fn classify_spans_lists_an_identifier() {
        let found = classify_spans(
            "let foo = foo;",
            "let foo = bar;",
            &Scope::line("src/main.rs", 2),
            3,
        );
        assert_eq!(found.len(), 1);
        let change = &found[0];
        assert_eq!(change.kind(), "identifier-renamed");
        assert_eq!(change.scope().as_str(), "src/main.rs:2(10-13)");
        assert_eq!(change.line_edit().expect("line").position(), (2, 3));
        assert_eq!(change.replaced_text(), Some(("foo", "bar")));
        assert_eq!(change.covered(), Some((10, 13)));
        assert_eq!(change.spans(), 1);
        let mut details = String::new();
        change.write_details(&mut details);
        assert_eq!(
            details,
            "      new: 3\n      oldname: \"foo\"\n      newname: \"bar\"\n"
        );
    }

    #[test]
    fn classify_spans_keeps_one_repeated_identifier() {
        let found = classify_spans(
            "let n = count;",
            "let n = total;",
            &Scope::line("src/main.rs", 8),
            9,
        );
        assert_eq!(found.len(), 1);
        let change = &found[0];
        assert_eq!(change.kind(), "identifier-renamed");
        assert_eq!(change.scope().as_str(), "src/main.rs:8");
        assert_eq!(change.line_edit().expect("line").position(), (8, 9));
        assert_eq!(change.replaced_text(), Some(("count", "total")));
        assert_eq!(change.covered(), Some((8, 13)));
        assert_eq!(change.spans(), 2);
        let mut details = String::new();
        change.write_details(&mut details);
        assert_eq!(
            details,
            "      new: 9\n      oldname: \"count\"\n      newname: \"total\"\n"
        );
    }

    #[test]
    fn classify_spans_lists_nothing_for_identical_text() {
        let found = classify_spans(
            "let n = 12;",
            "let n = 12;",
            &Scope::line("src/main.rs", 1),
            2,
        );
        assert!(found.is_empty());
    }

    /// One expression record: scope, new line, the two sides, where the text starts, and spans.
    fn listed_expression(
        path: &str,
        line: usize,
        new_line: usize,
        original_line: &str,
        updated_line: &str,
    ) -> (String, usize, String, String, usize, usize) {
        let found = classify_spans(
            original_line,
            updated_line,
            &Scope::line(path, line),
            new_line,
        );
        assert_eq!(found.len(), 1, "{original_line}");
        let change = &found[0];
        assert_eq!(change.kind(), "expression-changed", "{original_line}");
        let (original_text, updated_text) = change.replaced_text().expect("expression");
        let (_, new_line_no) = change.line_edit().expect("line").position();
        let (start, _) = change.covered().expect("place");
        let mut details = String::new();
        change.write_details(&mut details);
        assert!(!details.contains("spans"), "{original_line}");
        assert!(!details.contains("occurrence"), "{original_line}");
        assert!(!details.contains("position"), "{original_line}");
        (
            change.scope().as_str().to_string(),
            new_line_no,
            original_text.to_string(),
            updated_text.to_string(),
            start,
            change.spans(),
        )
    }

    #[test]
    fn expressions_widen_to_one_record() {
        let line = 4;
        let new_line = 9;
        assert_eq!(
            listed_expression(
                "src/main.rs",
                line,
                new_line,
                "return item;",
                "return item.trim();",
            ),
            (
                "src/main.rs:4".to_string(),
                new_line,
                "item".to_string(),
                "item.trim()".to_string(),
                7,
                1,
            )
        );
        assert_eq!(
            listed_expression(
                "src/main.rs",
                line,
                new_line,
                "\"src/main.rs\".to_string();",
                "Scope::file(\"src/main.rs\");",
            ),
            (
                "src/main.rs:4".to_string(),
                new_line,
                "\"src/main.rs\".to_string()".to_string(),
                "Scope::file(\"src/main.rs\")".to_string(),
                0,
                2,
            )
        );
        assert_eq!(
            listed_expression(
                "src/main.rs",
                line,
                new_line,
                "let n = x2foo;",
                "let n = 2foo;"
            ),
            (
                "src/main.rs:4".to_string(),
                new_line,
                "x2foo".to_string(),
                "2foo".to_string(),
                8,
                1,
            )
        );
        assert_eq!(
            listed_expression("src/main.rs", line, new_line, "foo + bar", "foo    - bar",),
            (
                "src/main.rs:4".to_string(),
                new_line,
                "foo + bar".to_string(),
                "foo    - bar".to_string(),
                0,
                1,
            )
        );
        assert_eq!(
            listed_expression(
                "src/main.rs",
                line,
                new_line,
                "return item",
                "return item + \"!\"",
            ),
            (
                "src/main.rs:4".to_string(),
                new_line,
                "item".to_string(),
                "item + \"!\"".to_string(),
                7,
                1,
            )
        );

        let original_line = "return item.f();";
        let updated_line = "return item.longer();";
        let found = classify_spans(
            original_line,
            updated_line,
            &Scope::line("src/main.rs", line),
            new_line,
        );
        assert_eq!(found.len(), 1, "{original_line}");
        let change = &found[0];
        assert_eq!(change.kind(), "identifier-renamed");
        assert_eq!(change.replaced_text(), Some(("f", "longer")));
        assert_eq!(change.covered(), Some((12, 13)));
        assert_eq!(change.spans(), 1);
    }

    /// The file line, the new line number, the two paths, where the path starts, and how many spans widened to it.
    fn import_moves(
        path: &str,
        old: usize,
        new_line: usize,
        original_line: &str,
        updated_line: &str,
    ) -> Vec<(String, usize, String, String, usize, usize)> {
        let found = classify_spans(
            original_line,
            updated_line,
            &Scope::line(path, old),
            new_line,
        );
        let mut values = Vec::new();
        for change in &found {
            assert_eq!(change.kind(), "import-moved");
            let (original_path, updated_path) = change.replaced_text().expect("import");
            let (_, new_line_no) = change.line_edit().expect("line").position();
            let (start, end) = change.covered().expect("span");
            assert_eq!(end, start + original_path.len());
            let mut details = String::new();
            change.write_details(&mut details);
            assert!(!details.contains("position"), "{details}");
            assert!(!details.contains("occurrence"), "{details}");
            values.push((
                change.scope().as_str().to_string(),
                new_line_no,
                original_path.to_string(),
                updated_path.to_string(),
                start,
                change.spans(),
            ));
        }
        values
    }

    #[test]
    fn import_paths_widen_to_a_move() {
        assert_eq!(
            import_moves(
                "src/main.rs",
                2,
                3,
                "use old::path::Item;",
                "use new::place::Item;"
            ),
            vec![(
                "src/main.rs:2".to_string(),
                3,
                "old::path::Item".to_string(),
                "new::place::Item".to_string(),
                4,
                3
            )]
        );
        assert_eq!(
            import_moves(
                "src/main.rs",
                5,
                8,
                "use old::path::Item;",
                "use new::path::Item;"
            ),
            vec![(
                "src/main.rs:5".to_string(),
                8,
                "old::path::Item".to_string(),
                "new::path::Item".to_string(),
                4,
                1
            )]
        );
        assert_eq!(
            import_moves(
                "src/main.rs",
                1,
                1,
                "    use old::path::Item;",
                "    use new::place::Widget;"
            ),
            vec![(
                "src/main.rs:1".to_string(),
                1,
                "old::path::Item".to_string(),
                "new::place::Widget".to_string(),
                8,
                5
            )]
        );
        assert_eq!(
            import_moves("src/main.rs", 4, 4, "use a;", "use longer::path;"),
            vec![(
                "src/main.rs:4".to_string(),
                4,
                "a".to_string(),
                "longer::path".to_string(),
                4,
                2
            )]
        );
        assert_eq!(
            import_moves(
                "src/main.rs",
                6,
                7,
                "use old::Item;",
                "use old::path::Item;"
            ),
            vec![(
                "src/main.rs:6".to_string(),
                7,
                "old::Item".to_string(),
                "old::path::Item".to_string(),
                4,
                1
            )]
        );
        assert_eq!(
            import_moves("pkg/app.py", 1, 2, "import old.pkg", "import new.module"),
            vec![(
                "pkg/app.py:1".to_string(),
                2,
                "old.pkg".to_string(),
                "new.module".to_string(),
                7,
                2
            )]
        );
        assert_eq!(
            import_moves(
                "pkg/app.py",
                3,
                3,
                "from old.pkg import name",
                "from new.mod import name"
            ),
            vec![(
                "pkg/app.py:3".to_string(),
                3,
                "old.pkg".to_string(),
                "new.mod".to_string(),
                5,
                2
            )]
        );
        assert_eq!(
            import_moves(
                "src/main.rs",
                9,
                9,
                "use old::path::Item; // keep",
                "use new::place::Item; // keep"
            ),
            vec![(
                "src/main.rs:9".to_string(),
                9,
                "old::path::Item".to_string(),
                "new::place::Item".to_string(),
                4,
                3
            )]
        );
        assert_eq!(
            import_moves(
                "src/main.c",
                1,
                1,
                "#include \"old/path.h\"",
                "#include \"new/place.h\""
            ),
            vec![(
                "src/main.c:1".to_string(),
                1,
                "old/path.h".to_string(),
                "new/place.h".to_string(),
                10,
                3
            )]
        );
        assert_eq!(
            import_moves(
                "src/main.c",
                2,
                2,
                "#include <old/a.h>",
                "#include <new/b.h>"
            ),
            vec![(
                "src/main.c:2".to_string(),
                2,
                "old/a.h".to_string(),
                "new/b.h".to_string(),
                10,
                2
            )]
        );
        assert_eq!(
            import_moves(
                "src/main.c",
                3,
                4,
                "#include <stdio.h>",
                "#include <stdlib.h>"
            ),
            vec![(
                "src/main.c:3".to_string(),
                4,
                "stdio.h".to_string(),
                "stdlib.h".to_string(),
                10,
                2
            )]
        );
        assert_eq!(
            import_moves(
                "src/main.c",
                5,
                5,
                "#include \"http://old/a.h\" // keep",
                "#include \"http://new/b.h\" // keep"
            ),
            vec![(
                "src/main.c:5".to_string(),
                5,
                "http://old/a.h".to_string(),
                "http://new/b.h".to_string(),
                10,
                2
            )]
        );
        assert_eq!(
            import_moves(
                "src/main.c",
                6,
                6,
                "#include <a.h>",
                "#include <longer/path.h>"
            ),
            vec![(
                "src/main.c:6".to_string(),
                6,
                "a.h".to_string(),
                "longer/path.h".to_string(),
                10,
                2
            )]
        );
        assert_eq!(
            import_moves(
                "src/main.go",
                8,
                9,
                "import \"old/pkg/item\"",
                "import \"new/place/item\""
            ),
            vec![(
                "src/main.go:8".to_string(),
                9,
                "old/pkg/item".to_string(),
                "new/place/item".to_string(),
                8,
                2
            )]
        );
        assert_eq!(
            import_moves(
                "src/app.js",
                1,
                2,
                "import { read } from \"./old/path.js\";",
                "import { read } from \"./new/place.js\";"
            ),
            vec![(
                "src/app.js:1".to_string(),
                2,
                "./old/path.js".to_string(),
                "./new/place.js".to_string(),
                22,
                3
            )]
        );
        assert_eq!(
            import_moves(
                "src/app.js",
                4,
                4,
                "import name from './old/path.js'",
                "import name from './longer/place.js'"
            ),
            vec![(
                "src/app.js:4".to_string(),
                4,
                "./old/path.js".to_string(),
                "./longer/place.js".to_string(),
                18,
                4
            )]
        );
    }

    #[test]
    fn classify_spans_keeps_one_repeated_import() {
        let found = classify_spans(
            "use old::path::Item;",
            "use new::place::Item;",
            &Scope::line("src/main.rs", 2),
            3,
        );
        assert_eq!(found.len(), 1);
        let change = &found[0];
        assert_eq!(change.kind(), "import-moved");
        assert_eq!(change.scope().as_str(), "src/main.rs:2");
        assert_eq!(change.line_edit().expect("line").position(), (2, 3));
        assert_eq!(
            change.replaced_text(),
            Some(("old::path::Item", "new::place::Item"))
        );
        assert_eq!(change.covered(), Some((4, 19)));
        assert_eq!(change.spans(), 3);
        let mut details = String::new();
        change.write_details(&mut details);
        assert_eq!(
            details,
            "      new: 3\n      oldPath: \"old::path::Item\"\n      newPath: \"new::place::Item\"\n"
        );
    }

    #[test]
    fn a_name_that_is_not_an_import_stays() {
        let found = classify_spans(
            "from old.pkg import name",
            "from old.pkg import title",
            &Scope::line("pkg/app.py", 2),
            4,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind(), "identifier-renamed");
        assert_eq!(found[0].replaced_text(), Some(("name", "title")));
        assert_eq!(found[0].covered(), Some((20, 24)));

        let found = classify_spans(
            "pub use old::path::Item;",
            "pub use new::place::Item;",
            &Scope::line("src/main.rs", 3),
            5,
        );
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].kind(), "identifier-renamed");
        assert_eq!(found[0].replaced_text(), Some(("old", "new")));
        assert_eq!(found[0].covered(), Some((8, 11)));
        assert_eq!(found[1].kind(), "identifier-renamed");
        assert_eq!(found[1].replaced_text(), Some(("path", "place")));
        assert_eq!(found[1].covered(), Some((13, 17)));

        let found = classify_spans(
            "let name = foo;",
            "let name = bar;",
            &Scope::line("src/main.rs", 1),
            1,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind(), "identifier-renamed");
        assert_eq!(found[0].replaced_text(), Some(("foo", "bar")));
    }

    #[test]
    fn an_import_beside_another_kind_is_listed() {
        let found = classify_spans(
            "from old.pkg import name",
            "from new.module import title",
            &Scope::line("pkg/app.py", 4),
            6,
        );
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].kind(), "import-moved");
        assert_eq!(found[0].replaced_text(), Some(("old.pkg", "new.module")));
        assert_eq!(found[0].covered(), Some((5, 12)));
        assert_eq!(found[0].spans(), 2);
        assert_eq!(found[1].kind(), "identifier-renamed");
        assert_eq!(found[1].replaced_text(), Some(("name", "title")));
        assert_eq!(found[1].covered(), Some((20, 24)));
    }

    #[test]
    fn a_name_beside_a_quoted_import_is_listed() {
        let found = classify_spans(
            "import alias \"old/pkg\"",
            "import other \"new/place\"",
            &Scope::line("src/main.go", 3),
            4,
        );
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].kind(), "identifier-renamed");
        assert_eq!(found[0].replaced_text(), Some(("alias", "other")));
        assert_eq!(found[0].covered(), Some((7, 12)));
        assert_eq!(found[1].kind(), "import-moved");
        assert_eq!(found[1].replaced_text(), Some(("old/pkg", "new/place")));
        assert_eq!(found[1].covered(), Some((14, 21)));
        assert_eq!(found[1].spans(), 2);

        let found = classify_spans(
            "import { foo } from \"./old/path.js\";",
            "import { bar } from \"./new/place.js\";",
            &Scope::line("src/app.js", 2),
            3,
        );
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].kind(), "identifier-renamed");
        assert_eq!(found[0].replaced_text(), Some(("foo", "bar")));
        assert_eq!(found[0].covered(), Some((9, 12)));
        assert_eq!(found[1].kind(), "import-moved");
        assert_eq!(
            found[1].replaced_text(),
            Some(("./old/path.js", "./new/place.js"))
        );
        assert_eq!(found[1].covered(), Some((21, 34)));
        assert_eq!(found[1].spans(), 3);
    }

    #[test]
    fn a_string_that_is_not_the_import_path_is_a_string() {
        assert_eq!(
            inside_changes(
                "src/main.go",
                4,
                4,
                "fmt.Println(\"old\")",
                "fmt.Println(\"new\")"
            ),
            vec![(
                "string-modified".into(),
                "src/main.go:4".into(),
                "old".into(),
                "new".into()
            )]
        );
        assert_eq!(
            inside_changes(
                "src/app.js",
                5,
                5,
                "export { read } from \"./old/path.js\";",
                "export { read } from \"./new/place.js\";"
            ),
            vec![
                (
                    "string-modified".into(),
                    "src/app.js:5(24-27)".into(),
                    "old".into(),
                    "new".into()
                ),
                (
                    "string-modified".into(),
                    "src/app.js:5(29-29)".into(),
                    "".into(),
                    "l".into()
                ),
                (
                    "string-modified".into(),
                    "src/app.js:5(30-32)".into(),
                    "th".into(),
                    "ce".into()
                ),
            ]
        );

        let found = classify_spans(
            "#include \"old.h\"",
            "#include <old.h>",
            &Scope::line("src/main.c", 7),
            7,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind(), "line-modified");
    }

    #[test]
    fn an_import_written_inside_a_string_is_a_string() {
        assert_eq!(
            inside_changes(
                "src/main.rs",
                2,
                2,
                "use \"old::path\";",
                "use \"new::path\";"
            ),
            vec![(
                "string-modified".into(),
                "src/main.rs:2".into(),
                "old".into(),
                "new".into()
            )]
        );
        assert_eq!(
            inside_changes(
                "src/Main.java",
                3,
                3,
                "import \"old.pkg\";",
                "import \"new.pkg\";"
            ),
            vec![(
                "string-modified".into(),
                "src/Main.java:3".into(),
                "old".into(),
                "new".into()
            )]
        );
        assert_eq!(
            inside_changes(
                "pkg/app.py",
                4,
                4,
                "import \"old.pkg\"",
                "import \"new.pkg\""
            ),
            vec![(
                "string-modified".into(),
                "pkg/app.py:4".into(),
                "old".into(),
                "new".into()
            )]
        );
    }

    #[test]
    fn an_import_in_a_comment_is_a_comment() {
        assert_eq!(
            inside_changes(
                "src/main.rs",
                3,
                4,
                "// use old::path::Item;",
                "// use new::place::Item;"
            ),
            vec![
                (
                    "comment-modified".into(),
                    "src/main.rs:3(7-10)".into(),
                    "old".into(),
                    "new".into()
                ),
                (
                    "comment-modified".into(),
                    "src/main.rs:3(13-13)".into(),
                    "".into(),
                    "l".into()
                ),
                (
                    "comment-modified".into(),
                    "src/main.rs:3(14-16)".into(),
                    "th".into(),
                    "ce".into()
                ),
            ]
        );
    }

    #[test]
    fn an_inserted_blank_run_is_whitespace_added() {
        let found = classify_spans(
            "let value = 1;",
            "let  value = 1;",
            &Scope::line("src/main.rs", 2),
            3,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind(), "whitespace-added");
        assert_eq!(found[0].scope().as_str(), "src/main.rs:2");
        assert_eq!(found[0].line_edit().expect("line").position(), (2, 3));
        assert_eq!(
            written(&found[0]),
            "      new: 3\n      start: 3\n      text: \" \"\n"
        );

        let indent = classify_spans(
            "let value = 1;",
            "    let value = 1;",
            &Scope::line("src/main.rs", 4),
            4,
        );
        assert_eq!(indent.len(), 1);
        assert_eq!(
            written(&indent[0]),
            "      new: 4\n      start: 0\n      text: \"    \"\n"
        );

        let longer = classify_spans(
            "  let value = 1;",
            "    let value = 1;",
            &Scope::line("src/main.rs", 5),
            6,
        );
        assert_eq!(longer.len(), 1);
        assert_eq!(
            written(&longer[0]),
            "      new: 6\n      start: 0\n      text: \"  \"\n"
        );

        let tab = classify_spans(
            "let value = 1;",
            "let \tvalue = 1;",
            &Scope::line("src/main.rs", 7),
            8,
        );
        assert_eq!(tab.len(), 1);
        assert_eq!(tab[0].kind(), "whitespace-added");
        assert_eq!(
            written(&tab[0]),
            "      new: 8\n      start: 4\n      text: \"\\t\"\n"
        );

        let mixed = classify_spans(
            "let value = 1;",
            "let \t value = 1;",
            &Scope::line("src/main.rs", 9),
            9,
        );
        assert_eq!(mixed.len(), 1);
        assert_eq!(mixed[0].kind(), "whitespace-added");
        assert_eq!(
            written(&mixed[0]),
            "      new: 9\n      start: 3\n      text: \" \\t\"\n"
        );

        let split = classify_spans("foobar", "foo bar", &Scope::line("src/main.rs", 8), 9);
        assert_eq!(split.len(), 1);
        assert_eq!(split[0].kind(), "whitespace-added");
        assert_eq!(
            written(&split[0]),
            "      new: 9\n      start: 3\n      text: \" \"\n"
        );
    }

    #[test]
    fn a_deleted_blank_run_is_whitespace_removed() {
        let found = classify_spans(
            "let  value = 1;",
            "let value = 1;",
            &Scope::line("src/main.rs", 2),
            3,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind(), "whitespace-removed");
        assert_eq!(found[0].scope().as_str(), "src/main.rs:2");
        assert_eq!(
            written(&found[0]),
            "      new: 3\n      start: 3\n      count: 1\n"
        );

        let indent = classify_spans(
            "    let value = 1;",
            "let value = 1;",
            &Scope::line("src/main.rs", 4),
            5,
        );
        assert_eq!(indent.len(), 1);
        assert_eq!(
            written(&indent[0]),
            "      new: 5\n      start: 0\n      count: 4\n"
        );

        let tab = classify_spans(
            "\tlet value = 1;",
            "let value = 1;",
            &Scope::line("src/main.rs", 6),
            6,
        );
        assert_eq!(tab.len(), 1);
        assert_eq!(tab[0].kind(), "whitespace-removed");
        assert_eq!(
            written(&tab[0]),
            "      new: 6\n      start: 0\n      count: 1\n"
        );

        let shorter = classify_spans(
            "    let value = 1;",
            "  let value = 1;",
            &Scope::line("src/main.rs", 7),
            8,
        );
        assert_eq!(shorter.len(), 1);
        assert_eq!(shorter[0].kind(), "whitespace-removed");
        assert_eq!(
            written(&shorter[0]),
            "      new: 8\n      start: 0\n      count: 2\n"
        );
    }

    #[test]
    fn a_character_before_the_blank_counts_once() {
        let found = classify_spans(
            "let café = 1;",
            "let café  = 1;",
            &Scope::line("src/main.rs", 2),
            2,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind(), "whitespace-added");
        assert_eq!(
            written(&found[0]),
            "      new: 2\n      start: 8\n      text: \" \"\n"
        );
    }

    #[test]
    fn a_blank_run_beside_another_kind_is_listed() {
        let found = classify_spans(
            "let value = 1;",
            "let  value = 2;",
            &Scope::line("src/main.rs", 3),
            5,
        );
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].kind(), "whitespace-added");
        assert_eq!(found[0].scope().as_str(), "src/main.rs:3");
        assert_eq!(
            written(&found[0]),
            "      new: 5\n      start: 3\n      text: \" \"\n"
        );
        assert_eq!(found[1].kind(), "constant-changed");
        assert_eq!(found[1].replaced_text(), Some(("1", "2")));
        assert_eq!(found[1].line_edit().expect("line").position(), (3, 5));

        let found = classify_spans(
            "    let foo = 1;",
            "let bar = 1;",
            &Scope::line("src/main.rs", 8),
            9,
        );
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].kind(), "whitespace-removed");
        assert_eq!(
            written(&found[0]),
            "      new: 9\n      start: 0\n      count: 4\n"
        );
        assert_eq!(found[1].kind(), "identifier-renamed");
        assert_eq!(found[1].replaced_text(), Some(("foo", "bar")));
        assert_eq!(found[1].scope().as_str(), "src/main.rs:8");
    }

    #[test]
    fn two_blank_runs_on_one_line_are_both_listed() {
        let found = classify_spans(
            "let value = 1;",
            "  let  value = 1;",
            &Scope::line("src/main.rs", 2),
            4,
        );
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].kind(), "whitespace-added");
        assert_eq!(found[1].kind(), "whitespace-added");
        assert_eq!(found[0].scope().as_str(), "src/main.rs:2");
        assert_eq!(found[1].scope().as_str(), "src/main.rs:2");
        assert_eq!(
            written(&found[0]),
            "      new: 4\n      start: 0\n      text: \"  \"\n"
        );
        assert_eq!(
            written(&found[1]),
            "      new: 4\n      start: 3\n      text: \" \"\n"
        );
    }

    #[test]
    fn a_blank_replacement_is_modified() {
        let found = classify_spans(
            "    let value = 1;",
            "\tlet value = 1;",
            &Scope::line("src/main.rs", 2),
            2,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind(), "line-modified");
        assert!(found[0].line_edit().expect("line").is_whitespace());

        let found = classify_spans(
            "let value = 1;",
            "let\u{00a0}value = 1;",
            &Scope::line("src/main.rs", 3),
            3,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind(), "line-modified");
        assert!(!found[0].line_edit().expect("line").is_whitespace());

        let found = classify_spans(
            "let value = 1;",
            "let value = 1;\r",
            &Scope::line("src/main.rs", 4),
            4,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind(), "line-modified");
    }

    #[test]
    fn a_blank_inside_a_string_or_comment_stays_inside() {
        assert_eq!(
            inside_changes("src/main.rs", 5, 5, "let s = \"a b\";", "let s = \"a  b\";"),
            vec![(
                "string-modified".into(),
                "src/main.rs:5(10-10)".into(),
                "".into(),
                " ".into()
            )]
        );
        assert_eq!(
            inside_changes("src/main.rs", 6, 7, "// a b", "// a  b"),
            vec![(
                "comment-modified".into(),
                "src/main.rs:6(4-4)".into(),
                "".into(),
                " ".into()
            )]
        );
    }

    #[test]
    fn a_blank_in_the_same_span_as_another_edit_is_modified() {
        let found = classify_spans(
            "let n = 1;",
            "let n =  2;",
            &Scope::line("src/main.rs", 2),
            2,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind(), "line-modified");

        let found = classify_spans(
            "let foo = 1;",
            "let  bar = 1;",
            &Scope::line("src/main.rs", 4),
            4,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind(), "line-modified");
    }

    fn written(change: &dyn Change) -> String {
        let mut details = String::new();
        change.write_details(&mut details);
        details
    }
}
