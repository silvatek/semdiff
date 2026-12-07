//! Changes read from the changed spans on one line.
//!
//! Each changed span is classified on its own. A span inside a string or a
//! comment does not classify. A span that widens to the same kind of change
//! at the same place as one already kept is counted on that change. When
//! every span classifies and the changes do not cover the same bytes, the
//! line is those changes. Anything else on two different lines is one
//! modification.

#![cfg_attr(not(test), allow(dead_code))]

use crate::change::{Change, ChangeList, ConstantChanged, LineModified, Scope};
use crate::dialect::{dialect_for_path, Dialect};

use super::{find_changed_spans, Edge, Span};

/// The changes for the changed spans on one line.
///
/// `scope` names that line in the old file. `new_line_number` is that line in
/// the new file. The list is empty when the two texts are the same. A span
/// that widens to a change already kept is counted on that change. Spans
/// that do not all classify, and changes that cover the same bytes, are one
/// modified line.
pub(crate) fn classify_spans(
    original_text: &str,
    new_text: &str,
    scope: &Scope,
    new_line_number: usize,
) -> ChangeList {
    if original_text == new_text {
        return ChangeList::new();
    }
    let spans = find_changed_spans(original_text, new_text);
    let mut changes = ChangeList::new();
    for span in &spans {
        if let Some(change) = classify_span(original_text, new_text, span, scope, new_line_number) {
            if let Some(index) = find_duplicate(&changes, change.as_ref()) {
                changes.get_mut(index).increment_spans();
            } else {
                changes.add_record(change);
            }
        }
    }
    if all_spans_classified(&changes, &spans) && !overlaps(&changes) {
        changes
    } else {
        modified_line(original_text, new_text, scope, new_line_number)
    }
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
/// A span inside a string or a comment does not classify. Otherwise the span
/// is tried as an integer. `None` means it is not that integer.
fn classify_span(
    old_line: &str,
    new_line: &str,
    span: &Span<'_>,
    scope: &Scope,
    new_line_number: usize,
) -> Option<Box<dyn Change>> {
    if span_inside_string_or_comment(scope.path(), old_line, new_line, span) {
        return None;
    }
    try_integer(old_line, new_line, span, scope, new_line_number)
}

/// Whether either side of `span` lies inside a string or a comment.
///
/// A file with no dialect has neither.
fn span_inside_string_or_comment(
    path: &str,
    old_line: &str,
    new_line: &str,
    span: &Span<'_>,
) -> bool {
    let Some(dialect) = dialect_for_path(path) else {
        return false;
    };
    if inside_string_or_comment(dialect, old_line, span.start, span.range().end) {
        return true;
    }
    let Some(text) = span.new_text else {
        return false;
    };
    let Some(start) = offset_in(new_line, text) else {
        return false;
    };
    inside_string_or_comment(dialect, new_line, start, start + text.len())
}

/// Whether `line[start..end]` lies inside a string or a comment.
fn inside_string_or_comment(dialect: &Dialect, line: &str, start: usize, end: usize) -> bool {
    super::span_in_string(dialect, line, start, end)
        || super::span_in_comment(dialect, line, start, end)
}

/// An integer replacing an integer on one span.
///
/// `None` means this span is not that integer.
fn try_integer(
    old_line: &str,
    new_line: &str,
    span: &Span<'_>,
    scope: &Scope,
    new_line_number: usize,
) -> Option<Box<dyn Change>> {
    let old = super::widen(span, |character, grown, edge| {
        is_integer_character(span.line, character, &grown, edge)
    })?;
    let new_text = span.new_text?;
    let new_start = offset_in(new_line, new_text)?;
    let new_end = new_start + new_text.len();
    let new_span = Span::simple(new_line, new_start..new_end);
    let new = super::widen(&new_span, |character, grown, edge| {
        is_integer_character(new_line, character, &grown, edge)
    })?;
    let old_value = old.original_text?;
    let new_value = new.original_text?;
    if !super::constant::is_integer(old_value) || !super::constant::is_integer(new_value) {
        return None;
    }
    let digits_at = old.start + old_value.find(|character: char| character.is_ascii_digit())?;
    let occurrence = occurrence_of_digits(old_line, digits_at)?;
    Some(Box::new(ConstantChanged::new(
        scope.clone(),
        new_line_number,
        old_value.to_string(),
        new_value.to_string(),
        occurrence,
        old.start,
    )))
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
    use crate::change::{Change, Scope};

    /// The file line, the new line number, the two integers, which copy changed, and where it starts.
    fn integer_changes(
        path: &str,
        old: usize,
        new_line: usize,
        old_text: &str,
        new_text: &str,
    ) -> Vec<(String, usize, String, String, usize, usize)> {
        let found = classify_spans(old_text, new_text, &Scope::line(path, old), new_line);
        let mut values = Vec::new();
        for change in &found {
            assert_eq!(change.kind(), "constant-changed");
            let (old_value, new_value) = change.replaced_text().expect("integer text");
            let (_, new_line_no) = change.line_edit().expect("line").position();
            values.push((
                change.scope().as_str().to_string(),
                new_line_no,
                old_value.to_string(),
                new_value.to_string(),
                recorded_detail(change, "occurrence"),
                recorded_detail(change, "position"),
            ));
        }
        values
    }

    fn recorded_detail(change: &dyn Change, name: &str) -> usize {
        let mut details = String::new();
        change.write_details(&mut details);
        let prefix = format!("{name}: ");
        details
            .lines()
            .find_map(|line| line.trim().strip_prefix(&prefix))
            .unwrap_or_else(|| panic!("{name}"))
            .parse()
            .unwrap_or_else(|_| panic!("{name} number"))
    }

    #[test]
    fn digits_widen_to_an_integer() {
        assert_eq!(
            integer_changes("src/main.rs", 2, 3, "let n = 12;", "let n = 13;"),
            vec![(
                "src/main.rs:2".to_string(),
                3,
                "12".to_string(),
                "13".to_string(),
                1,
                8
            )]
        );
        assert_eq!(
            integer_changes("src/main.rs", 5, 8, "let n = 9;", "let n = 10;"),
            vec![(
                "src/main.rs:5".to_string(),
                8,
                "9".to_string(),
                "10".to_string(),
                1,
                8
            )]
        );
        assert_eq!(
            integer_changes("src/lib.rs", 4, 4, "let n = 10;", "let n = 9;"),
            vec![(
                "src/lib.rs:4".to_string(),
                4,
                "10".to_string(),
                "9".to_string(),
                1,
                8
            )]
        );
        assert_eq!(
            integer_changes("src/main.rs", 1, 6, "let n = -9;", "let n = -10;"),
            vec![(
                "src/main.rs:1".to_string(),
                6,
                "-9".to_string(),
                "-10".to_string(),
                1,
                8
            )]
        );
        assert_eq!(
            integer_changes("src/main.rs", 7, 9, "let n = -12;", "let n = -3;"),
            vec![(
                "src/main.rs:7".to_string(),
                9,
                "-12".to_string(),
                "-3".to_string(),
                1,
                8
            )]
        );
        assert_eq!(
            integer_changes("src/main.rs", 3, 3, "let n = a-12;", "let n = a-13;"),
            vec![(
                "src/main.rs:3".to_string(),
                3,
                "12".to_string(),
                "13".to_string(),
                1,
                10
            )]
        );
        assert_eq!(
            integer_changes("src/main.rs", 11, 12, "let n = --12;", "let n = --13;"),
            vec![(
                "src/main.rs:11".to_string(),
                12,
                "12".to_string(),
                "13".to_string(),
                1,
                10
            )]
        );
        assert_eq!(
            integer_changes("src/main.rs", 2, 2, "let n: u32 = 9;", "let n: u32 = 10;"),
            vec![(
                "src/main.rs:2".to_string(),
                2,
                "9".to_string(),
                "10".to_string(),
                2,
                13
            )]
        );
        assert_eq!(
            integer_changes(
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
                2,
                19
            )]
        );
        assert_eq!(
            integer_changes(
                "src/main.rs",
                4,
                4,
                "let a = 12; let b = 34;",
                "let a = 13; let b = 35;"
            ),
            vec![
                (
                    "src/main.rs:4".to_string(),
                    4,
                    "12".to_string(),
                    "13".to_string(),
                    1,
                    8
                ),
                (
                    "src/main.rs:4".to_string(),
                    4,
                    "34".to_string(),
                    "35".to_string(),
                    2,
                    20
                )
            ]
        );
        assert_eq!(
            integer_changes("src/main.rs", 3, 3, "let n = 1; // 9", "let n = 2; // 9"),
            vec![(
                "src/main.rs:3".to_string(),
                3,
                "1".to_string(),
                "2".to_string(),
                1,
                8
            )]
        );
        assert_eq!(
            integer_changes(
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
                2,
                16
            )]
        );
        assert_eq!(
            integer_changes(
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
                2,
                21
            )]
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

    #[test]
    fn identical_lines_return_nothing() {
        assert_eq!(
            integer_changes("src/main.rs", 1, 2, "let n = 12;", "let n = 12;"),
            vec![]
        );
    }

    #[test]
    fn an_unclassified_line_is_modified() {
        assert_eq!(
            whole_line("src/main.rs", 1, 1, "let n = foo;", "let n = bar;"),
            ("src/main.rs".into(), 1, 1, "let n = bar;".into())
        );
        assert_eq!(
            whole_line("src/main.rs", 2, 2, "let n = 1;", "let n =  1;"),
            ("src/main.rs".into(), 2, 2, "let n =  1;".into())
        );
        assert_eq!(
            whole_line("src/main.rs", 3, 4, "let p = foo/bar;", "let p = foo/baz;"),
            ("src/main.rs".into(), 3, 4, "let p = foo/baz;".into())
        );
        assert_eq!(
            whole_line("src/main.rs", 4, 5, "let n = 1 + x;", "let n = 2 + y;"),
            ("src/main.rs".into(), 4, 5, "let n = 2 + y;".into())
        );
        assert_eq!(
            whole_line("src/main.rs", 8, 8, "let s = \"9\";", "let s = \"10\";"),
            ("src/main.rs".into(), 8, 8, "let s = \"10\";".into())
        );
        assert_eq!(
            whole_line("calc.py", 9, 9, "s = '''1'''", "s = '''2'''"),
            ("calc.py".into(), 9, 9, "s = '''2'''".into())
        );
        assert_eq!(
            whole_line("src/main.js", 10, 10, "const s = '12';", "const s = '13';"),
            ("src/main.js".into(), 10, 10, "const s = '13';".into())
        );
        assert_eq!(
            whole_line("src/main.rs", 11, 11, "/* 12 */", "/* 13 */"),
            ("src/main.rs".into(), 11, 11, "/* 13 */".into())
        );
    }

    #[test]
    fn a_span_inside_a_line_comment_is_modified() {
        let found = classify_spans("// 9", "// 10", &Scope::line("src/main.rs", 5), 6);
        assert_eq!(found.len(), 1);
        let change = &found[0];
        assert_eq!(change.kind(), "line-modified");
        let edit = change.line_edit().expect("line");
        assert_eq!(edit.position(), (5, 6));
        assert_eq!(edit.text(), Some("// 10"));
        assert!(edit.is_comment());

        let found = classify_spans("# 1", "# 2", &Scope::line("calc.py", 7), 7);
        assert_eq!(found.len(), 1);
        let change = &found[0];
        assert_eq!(change.kind(), "line-modified");
        let edit = change.line_edit().expect("line");
        assert_eq!(edit.text(), Some("# 2"));
        assert!(edit.is_comment());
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
        assert_eq!(recorded_detail(first, "position"), 8);
        assert_eq!(first.spans(), 2);
        let second = &found[1];
        assert_eq!(second.kind(), "constant-changed");
        assert_eq!(second.replaced_text(), Some(("5", "6")));
        assert_eq!(recorded_detail(second, "occurrence"), 2);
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
        assert_eq!(recorded_detail(change, "occurrence"), 1);
        assert_eq!(recorded_detail(change, "position"), 8);
        assert_eq!(change.spans(), 1);
    }

    #[test]
    fn classify_spans_lists_one_modified_line_for_a_mix() {
        let found = classify_spans(
            "let n = 12 + foo;",
            "let n = 13 + bar;",
            &Scope::line("src/main.rs", 4),
            5,
        );
        assert_eq!(found.len(), 1);
        let change = &found[0];
        assert_eq!(change.kind(), "line-modified");
        assert_eq!(change.scope().as_str(), "src/main.rs");
        let edit = change.line_edit().expect("line");
        assert_eq!(edit.position(), (4, 5));
        assert_eq!(edit.text(), Some("let n = 13 + bar;"));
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
        assert_eq!(recorded_detail(change, "occurrence"), 1);
        assert_eq!(recorded_detail(change, "position"), 8);
        assert_eq!(change.spans(), 2);
        let mut details = String::new();
        change.write_details(&mut details);
        assert!(!details.contains("spans"));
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
}
