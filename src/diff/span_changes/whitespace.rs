//! ASCII spaces and tabs, and a change that is only those characters.
//!
//! A space or a tab is blank. One run of them that was inserted, or one run
//! that was deleted, is a whitespace span. A line that also changes something
//! else is left for the other classifiers. A run of spaces replaced by tabs,
//! or tabs replaced by spaces, is not an insertion or a deletion. That
//! conversion can be its own record later.

use crate::change::{ChangeList, Scope, WhitespaceAdded, WhitespaceRemoved};

/// Whether `character` is an ASCII space or tab.
pub(crate) fn is_ascii_blank(character: char) -> bool {
    character == ' ' || character == '\t'
}

/// `text` without leading ASCII spaces and tabs.
pub(crate) fn trim_ascii_blank_start(text: &str) -> &str {
    text.trim_start_matches(is_ascii_blank)
}

/// `text` without ASCII spaces and tabs at either end.
pub(crate) fn strip_ascii_blank(text: &str) -> &str {
    text.trim_matches(is_ascii_blank)
}

/// Whether `text` is empty or only ASCII spaces and tabs.
pub(crate) fn only_ascii_blank(text: &str) -> bool {
    text.chars().all(is_ascii_blank)
}

/// The leading ASCII spaces and tabs of `text`.
pub(crate) fn leading_ascii_blank(text: &str) -> &str {
    let rest = trim_ascii_blank_start(text);
    &text[..text.len() - rest.len()]
}

/// A whitespace insertion or deletion that accounts for the whole line.
pub(crate) enum LineWhitespace {
    /// Spaces or tabs inserted at `start`.
    ///
    /// `start` is how many characters of the old line come before the
    /// insertion, counting from 0. `text` is those spaces and tabs.
    Added { start: usize, text: String },
    /// Spaces or tabs deleted at `start`.
    ///
    /// `start` is how many characters of the old line come before the
    /// deletion, counting from 0. `count` is how many characters were removed.
    Removed { start: usize, count: usize },
}

/// The whitespace span between two copies of one line.
///
/// `None` means the line is not only an insertion or a deletion of spaces and
/// tabs. The copies may still differ by a tab that replaced spaces, or by an
/// edit that is not whitespace.
pub(crate) fn line_whitespace(old_line: &str, new_line: &str) -> Option<LineWhitespace> {
    let old: Vec<char> = old_line.chars().collect();
    let new: Vec<char> = new_line.chars().collect();
    let mut prefix = 0;
    while prefix < old.len() && prefix < new.len() && old[prefix] == new[prefix] {
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < old.len() - prefix
        && suffix < new.len() - prefix
        && old[old.len() - 1 - suffix] == new[new.len() - 1 - suffix]
    {
        suffix += 1;
    }
    let old_mid = &old[prefix..old.len() - suffix];
    let new_mid = &new[prefix..new.len() - suffix];
    if old_mid.is_empty() && !new_mid.is_empty() && new_mid.iter().copied().all(is_ascii_blank) {
        return Some(LineWhitespace::Added {
            start: prefix,
            text: new_mid.iter().collect(),
        });
    }
    if new_mid.is_empty() && !old_mid.is_empty() && old_mid.iter().copied().all(is_ascii_blank) {
        return Some(LineWhitespace::Removed {
            start: prefix,
            count: old_mid.len(),
        });
    }
    None
}

/// Records the whitespace span on line `old` of `file`, when that is the whole edit.
///
/// `Ok(false)` means the line is not only inserted or deleted spaces and tabs,
/// so the caller classifies it another way. `old` and `new` are the line
/// numbers from the line diff. Tightening `file` to that old line reports an
/// error when `file` is not one file.
pub(crate) fn record(
    changes: &mut ChangeList,
    file: &Scope,
    old: usize,
    new: usize,
    old_line: &str,
    new_line: &str,
) -> Result<bool, String> {
    let Some(edit) = line_whitespace(old_line, new_line) else {
        return Ok(false);
    };
    let span = file
        .at_lines(old, old)
        .map_err(|scope| scope.tighten_error("tighten to old lines"))?;
    match edit {
        LineWhitespace::Added { start, text } => {
            changes.add(WhitespaceAdded::new(span, new, start, text));
        }
        LineWhitespace::Removed { start, count } => {
            changes.add(WhitespaceRemoved::new(span, new, start, count));
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::{line_whitespace, only_ascii_blank, LineWhitespace};

    #[test]
    fn an_inserted_run_is_added_at_the_character_before_it() {
        let edit = line_whitespace("let value = 1;", "let  value = 1;").expect("added");
        assert!(matches!(
            edit,
            LineWhitespace::Added { start: 4, ref text } if text == " "
        ));
        let indent = line_whitespace("let value = 1;", "    let value = 1;").expect("indent");
        assert!(matches!(
            indent,
            LineWhitespace::Added { start: 0, ref text } if text == "    "
        ));
        let longer = line_whitespace("  let value = 1;", "    let value = 1;").expect("longer");
        assert!(matches!(
            longer,
            LineWhitespace::Added { start: 2, ref text } if text == "  "
        ));
        let tab = line_whitespace("let value = 1;", "let \tvalue = 1;").expect("tab");
        assert!(matches!(
            tab,
            LineWhitespace::Added { start: 4, ref text } if text == "\t"
        ));
    }

    #[test]
    fn a_deleted_run_counts_the_characters() {
        let edit = line_whitespace("let  value = 1;", "let value = 1;").expect("removed");
        assert!(matches!(
            edit,
            LineWhitespace::Removed { start: 4, count: 1 }
        ));
        let indent = line_whitespace("    let value = 1;", "let value = 1;").expect("indent");
        assert!(matches!(
            indent,
            LineWhitespace::Removed { start: 0, count: 4 }
        ));
        let tab = line_whitespace("\tlet value = 1;", "let value = 1;").expect("tab");
        assert!(matches!(
            tab,
            LineWhitespace::Removed { start: 0, count: 1 }
        ));
    }

    #[test]
    fn a_character_before_the_edit_counts_once() {
        let edit = line_whitespace("let café = 1;", "let café  = 1;").expect("added");
        assert!(matches!(
            edit,
            LineWhitespace::Added { start: 9, ref text } if text == " "
        ));
    }

    #[test]
    fn a_replacement_or_a_second_edit_is_not_a_whitespace_span() {
        assert!(line_whitespace("    let value = 1;", "\tlet value = 1;").is_none());
        assert!(line_whitespace("\t", "    ").is_none());
        assert!(line_whitespace("let value = 1;", "  let value = 1; ").is_none());
        assert!(line_whitespace("let value = 1;", "let value = 2;").is_none());
        assert!(line_whitespace("let value = 1;", "    let value = 2;").is_none());
        assert!(line_whitespace("let value = 1;", "let value = 1;\r").is_none());
        assert!(line_whitespace("let value = 1;", "let\u{00a0}value = 1;").is_none());
        assert!(line_whitespace("same", "same").is_none());
    }

    #[test]
    fn a_blank_text_is_empty_or_spaces_and_tabs() {
        assert!(only_ascii_blank(""));
        assert!(only_ascii_blank(" "));
        assert!(only_ascii_blank("\t"));
        assert!(only_ascii_blank(" \t "));
        assert!(!only_ascii_blank(" a"));
        assert!(!only_ascii_blank("\n"));
        assert!(!only_ascii_blank("\u{00a0}"));
    }
}
