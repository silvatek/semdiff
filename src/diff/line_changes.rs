//! Identifying and classifying changes at the line level.

use super::span_changes::classify_spans;
use super::span_changes::whitespace::only_ascii_blank;
use crate::change::{
    disambiguate_file, merge_identifier_spans, merge_import_spans, ChangeList, LineAdded,
    LineRemoved, Scope,
};
use crate::dialect::{dialect_for_path, Dialect, Family};
use crate::Strings;

/// Line records for two copies of one file, when both copies are text.
///
/// `Ok(None)` means a copy is not text.
/// An empty list means the lines match. `file` is the scope those records share.
/// A scope that is not one file is an error. Each paired line is classified
/// from its changed spans.
pub(crate) fn text_line_changes(
    file: &Scope,
    before: &[u8],
    after: &[u8],
) -> Result<Option<ChangeList>, String> {
    let (Ok(before_text), Ok(after_text)) =
        (std::str::from_utf8(before), std::str::from_utf8(after))
    else {
        return Ok(None);
    };
    Ok(Some(line_changes(file, before_text, after_text)?))
}

/// Line additions, removals, and modifications between two copies of one text file.
///
/// The copies are split into lines, and one longest common subsequence picks the
/// lines that stayed. A walk along those matches turns each gap into a hunk.
/// Lines in a hunk pair from the top into modifications. Each of those lines
/// is classified from its changed spans.
/// An added or removed line is a full-line comment when that line opens with
/// the dialect's line comment. A modification is one when
/// both the original line and the updated line do. A file with no dialect is never a
/// comment. An added or removed line is blank when it holds only ASCII spaces
/// and tabs. A modification is margin whitespace when the dialect's reader
/// treats the difference as formatting. Leftover original lines were removed, and
/// leftover updated lines were added.
///
/// Each record carries `old` and `new`. `old` is a line in the original file. For an
/// added line it is the original line the text is inserted before, or one past the
/// last original line when the text is appended. `new` is a line in the updated file.
/// For a removed line it is the updated line that follows the removal, or one past
/// the last updated line when the removal is at the end. An identifier rename
/// records its original line in the scope, as `path:line`. A constant change does
/// the same. A line scope that would not say which text changed names the
/// characters, as `path:line(start-end)`. That is more than one change of the
/// same kind, or one change whose text is repeated. Renames of one name in
/// that file become `path:start-end` when every occurrence of the old name
/// between them is one of those renames. The merged run does not record
/// `new`. Import moves of one import join the same way.
/// The records are ordered by
/// `old`, then `new`, which walks the file from the top. Apply rebuilds the
/// file from the original positions, so that order is for reading.
pub(crate) fn line_changes(file: &Scope, before: &str, after: &str) -> Result<ChangeList, String> {
    let original_lines = split_text(before);
    let updated_lines = split_text(after);
    let matches = longest_common_subsequence(&original_lines.lines, &updated_lines.lines);
    let mut changes = ChangeList::new();
    for hunk in hunks(&original_lines.lines, &updated_lines.lines, &matches) {
        changes.append(changes_in_hunk(file, &hunk)?);
    }
    changes.sort_by_line();
    merge_identifier_spans(file, &original_lines.lines, &mut changes)?;
    merge_import_spans(file, &original_lines.lines, &mut changes)?;
    disambiguate_file(&mut changes, file.path(), &original_lines.lines);
    Ok(changes)
}

/// The lines of a text file, without their separating newlines.
///
/// A trailing newline is remembered so the file can be written back unchanged.
/// It is not itself a line. A carriage return stays on the line it follows.
pub(crate) struct Text {
    pub(crate) lines: Strings,
    pub(crate) trailing_newline: bool,
}

pub(crate) fn split_text(text: &str) -> Text {
    if text.is_empty() {
        return Text {
            lines: Vec::new(),
            trailing_newline: false,
        };
    }
    let trailing_newline = text.ends_with('\n');
    let mut lines: Strings = text.split('\n').map(str::to_string).collect();
    if trailing_newline {
        lines.pop();
    }
    Text {
        lines,
        trailing_newline,
    }
}

pub(crate) fn join_text(text: &Text) -> String {
    let mut joined = text.lines.join("\n");
    if text.trailing_newline {
        joined.push('\n');
    }
    joined
}

/// One line that occurs in both copies, in the same order.
struct CommonLine {
    original_index: usize,
    updated_index: usize,
}

/// The longest list of lines that occurs in both copies, in the same order.
///
/// A table records how long that list is for every prefix of the two files.
/// When the current lines are equal, the list is one longer than the list for
/// the prefixes that end just before them. Otherwise it is the longer of the
/// two prefixes that drop one of the current lines. Walking back from the
/// bottom-right cell recovers one such list. A line that occurs more than
/// once is paired with the earliest copy that still leaves the list as long,
/// so a later copy of a closing brace stays with the function that was added
/// or removed.
fn longest_common_subsequence(
    original_lines: &[String],
    updated_lines: &[String],
) -> Vec<CommonLine> {
    let lengths = common_lengths(original_lines, updated_lines);
    recover_common_lines(original_lines, updated_lines, &lengths)
}

/// How long the common subsequence is for every prefix of the two copies.
///
/// `lengths[original][updated]` is that length for the first `original` lines and the first
/// `updated` lines. The bottom-right cell is both copies taken whole.
pub(in crate::diff) fn common_lengths(
    original_lines: &[String],
    updated_lines: &[String],
) -> Vec<Vec<usize>> {
    let mut lengths = vec![vec![0; updated_lines.len() + 1]; original_lines.len() + 1];
    for original_index in 0..original_lines.len() {
        for updated_index in 0..updated_lines.len() {
            lengths[original_index + 1][updated_index + 1] =
                if original_lines[original_index] == updated_lines[updated_index] {
                    lengths[original_index][updated_index] + 1
                } else {
                    lengths[original_index][updated_index + 1]
                        .max(lengths[original_index + 1][updated_index])
                };
        }
    }
    lengths
}

/// One longest common subsequence, pairing a repeated line with its earliest copy.
///
/// The walk starts at the end of both files. When the current lines are equal
/// and dropping the later copy still leaves a list of the same length, that
/// later copy is left in the gap. The earlier copy is then the one that is
/// matched. A closing brace added or removed with its function stays in that
/// function's hunk instead of being paired with the brace that was already
/// there.
fn recover_common_lines(
    original_lines: &[String],
    updated_lines: &[String],
    lengths: &[Vec<usize>],
) -> Vec<CommonLine> {
    let mut matched = Vec::new();
    let mut original_index = original_lines.len();
    let mut updated_index = updated_lines.len();
    while original_index > 0 && updated_index > 0 {
        let same = original_lines[original_index - 1] == updated_lines[updated_index - 1];
        let length = lengths[original_index][updated_index];
        if same && lengths[original_index][updated_index - 1] == length {
            updated_index -= 1;
        } else if same && lengths[original_index - 1][updated_index] == length {
            original_index -= 1;
        } else if same {
            matched.push(CommonLine {
                original_index: original_index - 1,
                updated_index: updated_index - 1,
            });
            original_index -= 1;
            updated_index -= 1;
        } else if lengths[original_index - 1][updated_index]
            >= lengths[original_index][updated_index - 1]
        {
            original_index -= 1;
        } else {
            updated_index -= 1;
        }
    }
    matched.reverse();
    matched
}

/// Original and updated lines that sit in one gap between common lines.
///
/// `next_original_line` and `next_updated_line` are the 1-based lines just after the gap.
/// An addition is inserted before `next_original_line`. A removal is followed by
/// `next_updated_line`. Either one is one past the end when the gap reaches the end.
struct Hunk {
    original_lines: Vec<IndexedLine>,
    updated_lines: Vec<IndexedLine>,
    next_original_line: usize,
    next_updated_line: usize,
}

struct IndexedLine {
    index: usize,
    text: String,
}

/// The gaps between matched lines, including anything before the first match and after the last.
fn hunks(original_lines: &[String], updated_lines: &[String], matches: &[CommonLine]) -> Vec<Hunk> {
    let mut found = Vec::new();
    let mut original_index = 0;
    let mut updated_index = 0;
    for common in matches {
        push_hunk(
            &mut found,
            original_lines,
            updated_lines,
            original_index,
            common.original_index,
            updated_index,
            common.updated_index,
        );
        original_index = common.original_index + 1;
        updated_index = common.updated_index + 1;
    }
    push_hunk(
        &mut found,
        original_lines,
        updated_lines,
        original_index,
        original_lines.len(),
        updated_index,
        updated_lines.len(),
    );
    found
}

fn push_hunk(
    hunks: &mut Vec<Hunk>,
    original_lines: &[String],
    updated_lines: &[String],
    original_from: usize,
    original_to: usize,
    updated_from: usize,
    updated_to: usize,
) {
    if original_from == original_to && updated_from == updated_to {
        return;
    }
    hunks.push(Hunk {
        original_lines: indexed(original_lines, original_from, original_to),
        updated_lines: indexed(updated_lines, updated_from, updated_to),
        next_original_line: original_to + 1,
        next_updated_line: updated_to + 1,
    });
}

fn indexed(lines: &[String], from: usize, to: usize) -> Vec<IndexedLine> {
    lines[from..to]
        .iter()
        .enumerate()
        .map(|(offset, text)| IndexedLine {
            index: from + offset,
            text: text.clone(),
        })
        .collect()
}

/// Modifications for the paired lines in a hunk, then removals, then additions.
///
/// Pairing runs from the top of the hunk. A line left over on the original side was
/// removed. A line left over on the updated side was added. A blank line, empty
/// or holding only ASCII spaces and tabs, is whitespace when the file has a
/// dialect. A paired line is classified from its changed spans.
fn changes_in_hunk(file: &Scope, hunk: &Hunk) -> Result<ChangeList, String> {
    let path = file.path();
    let paired = hunk.original_lines.len().min(hunk.updated_lines.len());
    let mut changes = ChangeList::new();
    for offset in 0..paired {
        let original = hunk.original_lines[offset].index + 1;
        let updated = hunk.updated_lines[offset].index + 1;
        let original_text = &hunk.original_lines[offset].text;
        let updated_text = &hunk.updated_lines[offset].text;
        classify_line_spans(
            &mut changes,
            file,
            original,
            updated,
            original_text,
            updated_text,
        )?;
    }
    for line in &hunk.original_lines[paired..] {
        changes.add(LineRemoved::new(
            file.clone(),
            line.index + 1,
            hunk.next_updated_line,
            line.text.clone(),
            full_line_comment(path, &line.text),
            blank_line(path, &line.text),
        ));
    }
    for line in &hunk.updated_lines[paired..] {
        changes.add(LineAdded::new(
            file.clone(),
            hunk.next_original_line,
            line.index + 1,
            line.text.clone(),
            full_line_comment(path, &line.text),
            blank_line(path, &line.text),
        ));
    }
    Ok(changes)
}

/// The changes for one paired line, read from its changed spans.
fn classify_line_spans(
    changes: &mut ChangeList,
    file: &Scope,
    original: usize,
    updated: usize,
    original_text: &str,
    updated_text: &str,
) -> Result<(), String> {
    let scope = file
        .at_lines(original, original)
        .map_err(|scope| scope.tighten_error("tighten to old lines"))?;
    changes.append(classify_spans(original_text, updated_text, &scope, updated));
    Ok(())
}

/// Whether `line` introduces this dialect's line comment before any other text.
///
/// Leading whitespace is skipped. The line-comment marker then has to be the
/// next characters. A block comment is not recognized here.
fn introduces_line_comment(dialect: &Dialect, line: &str) -> bool {
    line.trim_start().starts_with(dialect.line_comment)
}

/// Whether `text` is a full-line comment for the file at `path`.
///
/// Every line has to introduce the dialect's line comment. A file with no
/// dialect is not a comment. An empty line is not one either.
pub(crate) fn full_line_comment(path: &str, text: &str) -> bool {
    let Some(dialect) = dialect_for_path(path) else {
        return false;
    };
    if text.is_empty() {
        return false;
    }
    text.split('\n')
        .all(|line| introduces_line_comment(dialect, line))
}

/// Whether `text` is a blank line for the file at `path`.
///
/// A blank line is empty or holds only ASCII spaces and tabs. A known dialect
/// ignores that line, so editing one has no functional effect. A file with
/// no dialect is not blank for this purpose. A comment, a carriage return, or
/// any other character keeps the line unflagged.
fn blank_line(path: &str, text: &str) -> bool {
    if dialect_for_path(path).is_none() {
        return false;
    }
    text.split('\n').all(only_ascii_blank)
}

/// Whether changing `original_line` into `updated_line` touches only an insignificant margin.
///
/// The dialect's reader decides. In the C family, braces mark the block, so
/// indentation is formatting. In Python, a leading indent change is a block
/// boundary. Trailing space is insignificant in either reader. A file with no
/// dialect is not whitespace. A carriage return stays part of the line.
pub(crate) fn margin_whitespace(path: &str, original_line: &str, updated_line: &str) -> bool {
    let Some(dialect) = dialect_for_path(path) else {
        return false;
    };
    match dialect.family {
        Family::CFamily => crate::family::c_family::margin_whitespace(original_line, updated_line),
        Family::Python => {
            crate::family::python::margin_whitespace(dialect, original_line, updated_line)
        }
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use std::path::Path;

    use super::{
        blank_line, full_line_comment, introduces_line_comment, line_changes, margin_whitespace,
    };
    use crate::change::{ChangeList, Scope};
    use crate::dialect::{ANSI_C, JAVASCRIPT, PYTHON, RUST};
    use crate::filesystem::{FileSystem, MemoryFileSystem};

    /// The file after the change list is applied to `original`.
    fn applied(path: &str, original: &str, changes: &ChangeList) -> String {
        let fs = MemoryFileSystem::new();
        let file = Path::new(path);
        if let Some(parent) = file.parent() {
            if !parent.as_os_str().is_empty() {
                fs.create_dir(parent).unwrap();
            }
        }
        fs.write(file, original.as_bytes()).unwrap();
        let document = crate::semdif::document(changes);
        let parsed = crate::semdif::parse_changes(&document).expect("parse");
        crate::apply::apply_changes(&fs, &parsed, Path::new("."), false).expect("apply");
        String::from_utf8(fs.read(file).unwrap()).expect("utf-8")
    }

    fn has_kind(changes: &ChangeList, kind: &str) -> bool {
        (0..changes.len()).any(|index| changes[index].kind() == kind)
    }

    /// A call joined onto the previous line is that whole line, and applying
    /// it reproduces the file.
    #[test]
    fn a_call_joined_onto_the_previous_line_is_the_whole_line() {
        let original = "    fs.read(&full)\n        .map_err(|error| format!(\"cannot read {}: {error}\", full.display()))\n";
        let updated = "    fs.read(&full).map_err(String::from)\n";
        let changes = line_changes(&Scope::file("src/diff.rs"), original, updated).expect("lines");
        let kinds: Vec<_> = (0..changes.len())
            .map(|index| changes[index].kind())
            .collect();
        assert_eq!(kinds, ["line-modified", "line-removed"]);
        assert_eq!(applied("src/diff.rs", original, &changes), updated);
    }

    /// A comment word of the rename's text is included in the rename, and apply
    /// changes that comment.
    #[test]
    fn a_comment_word_of_the_same_text_joins_the_renames_and_applies() {
        let original = "fn foo() {}\n// foo\nfn foo() {}\n";
        let updated = "fn bar() {}\n// bar\nfn bar() {}\n";
        let changes = line_changes(&Scope::file("src/main.rs"), original, updated).expect("lines");

        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].kind(), "identifier-renamed");
        assert_eq!(changes[0].scope(), "src/main.rs:1-3");
        assert_eq!(applied("src/main.rs", original, &changes), updated);
    }

    /// A comment word of different text stays a word change. Apply changes both.
    #[test]
    fn a_comment_word_of_different_text_stays_and_applies() {
        let original = "fn foo() {}\n// keep\nfn foo() {}\n";
        let updated = "fn bar() {}\n// kept\nfn bar() {}\n";
        let changes = line_changes(&Scope::file("src/main.rs"), original, updated).expect("lines");

        assert_eq!(changes.len(), 2);
        assert!(has_kind(&changes, "identifier-renamed"));
        assert!(has_kind(&changes, "word-changed"));
        assert_eq!(changes[0].scope(), "src/main.rs:1-3");
        assert_eq!(applied("src/main.rs", original, &changes), updated);
    }

    /// The name and the same word on one line stay two changes. Apply changes both.
    #[test]
    fn a_string_beside_its_rename_stays_a_word_and_applies() {
        let original = "let foo = \"foo\";\n";
        let updated = "let bar = \"bar\";\n";
        let changes = line_changes(&Scope::file("src/main.rs"), original, updated).expect("lines");

        assert_eq!(changes.len(), 2);
        assert!(has_kind(&changes, "identifier-renamed"));
        assert!(has_kind(&changes, "word-changed"));
        assert_eq!(applied("src/main.rs", original, &changes), updated);
    }

    #[test]
    fn a_line_comment_is_the_first_non_whitespace() {
        assert!(introduces_line_comment(&RUST, "// note"));
        assert!(introduces_line_comment(&RUST, "    /// doc"));
        assert!(introduces_line_comment(&RUST, "//! inner"));
        assert!(!introduces_line_comment(&RUST, "let x = 1; // note"));
        assert!(!introduces_line_comment(&RUST, "/* block */"));
        assert!(!introduces_line_comment(&RUST, "#[allow(dead_code)]"));
        assert!(!introduces_line_comment(&RUST, ""));
        assert!(!introduces_line_comment(&RUST, "    "));
        assert!(introduces_line_comment(&PYTHON, "# note"));
        assert!(introduces_line_comment(&PYTHON, "  # note"));
        assert!(!introduces_line_comment(&PYTHON, "x = 1  # note"));
        assert!(!introduces_line_comment(&PYTHON, "// not python"));
        assert!(introduces_line_comment(&JAVASCRIPT, "// note"));
        assert!(introduces_line_comment(&JAVASCRIPT, "    // note"));
        assert!(!introduces_line_comment(
            &JAVASCRIPT,
            "const x = 1; // note"
        ));
        assert!(!introduces_line_comment(&JAVASCRIPT, "/* block */"));
        assert!(introduces_line_comment(&ANSI_C, "// note"));
        assert!(introduces_line_comment(&ANSI_C, "    // note"));
        assert!(!introduces_line_comment(&ANSI_C, "int n; // note"));
        assert!(!introduces_line_comment(&ANSI_C, "/* note */"));
    }

    #[test]
    fn a_full_line_comment_needs_a_known_dialect() {
        assert!(full_line_comment("src/main.rs", "// note"));
        assert!(full_line_comment("src/main.rs", "// one\n// two"));
        assert!(!full_line_comment("src/main.rs", "// one\nlet x = 1;"));
        assert!(!full_line_comment("src/main.rs", "/* note */"));
        assert!(full_line_comment("calc.py", "# note"));
        assert!(full_line_comment("src/main.js", "// note"));
        assert!(full_line_comment("src/main.js", "// one\n// two"));
        assert!(!full_line_comment("src/main.js", "/* note */"));
        assert!(full_line_comment("src/main.c", "// note"));
        assert!(!full_line_comment("src/main.c", "/* note */"));
        assert!(!full_line_comment("src/main.c", "int n;"));
        assert!(!full_line_comment("notes.txt", "// note"));
        assert!(!full_line_comment("main.rs.bak", "// note"));
        assert!(!full_line_comment("src/main.rs", ""));
    }

    #[test]
    fn a_blank_line_needs_a_known_dialect() {
        assert!(blank_line("src/main.rs", ""));
        assert!(blank_line("src/main.rs", " "));
        assert!(blank_line("src/main.rs", "\t"));
        assert!(blank_line("src/main.rs", " \t "));
        assert!(blank_line("calc.py", ""));
        assert!(blank_line("calc.py", "  "));
        assert!(blank_line("src/main.js", ""));
        assert!(blank_line("src/main.js", "  "));
        assert!(blank_line("src/main.c", ""));
        assert!(blank_line("src/main.c", "  "));
        assert!(!blank_line("src/main.rs", "\r"));
        assert!(!blank_line("src/main.rs", " \r"));
        assert!(!blank_line("src/main.rs", "\u{00a0}"));
        assert!(!blank_line("src/main.rs", "let x = 1;"));
        assert!(!blank_line("src/main.rs", "    let x = 1;"));
        assert!(!blank_line("calc.py", "    x = 1"));
        assert!(!blank_line("src/main.rs", "// note"));
        assert!(!blank_line("src/main.rs", "  // note"));
        assert!(!blank_line("calc.py", "# note"));
        assert!(!blank_line("notes.txt", ""));
        assert!(!blank_line("notes.txt", " "));
        assert!(!blank_line("main.rs.bak", " "));
    }

    #[test]
    fn margin_whitespace_follows_the_block_edge() {
        assert!(margin_whitespace(
            "src/main.rs",
            "let value = 1;",
            "    let value = 1;"
        ));
        assert!(margin_whitespace(
            "src/main.rs",
            "let value = 1;",
            "let value = 1; "
        ));
        assert!(margin_whitespace(
            "src/main.rs",
            "let value = 1;",
            "\tlet value = 1;\t"
        ));
        assert!(margin_whitespace("src/main.rs", "// note", "    // note"));
        assert!(margin_whitespace(
            "src/main.js",
            "let value = 1;",
            "    let value = 1;"
        ));
        assert!(margin_whitespace(
            "src/main.js",
            "const trailing = 1;",
            "const trailing = 1; "
        ));
        assert!(margin_whitespace(
            "src/main.js",
            "// margin",
            "    // margin"
        ));
        assert!(margin_whitespace(
            "src/main.c",
            "int value = 1;",
            "    int value = 1;"
        ));
        assert!(margin_whitespace(
            "src/main.c",
            "int trailing = 1;",
            "int trailing = 1; "
        ));
        assert!(margin_whitespace("calc.py", "x = 1", "x = 1 "));
        assert!(margin_whitespace("calc.py", "x = 1", "x = 1\t"));
        assert!(margin_whitespace("calc.py", "# note", "  # note"));
        assert!(margin_whitespace("calc.py", "# note", "# note "));
        assert!(margin_whitespace("src/main.rs", "    ", "\t"));
        assert!(margin_whitespace("calc.py", "", "  "));
        assert!(!margin_whitespace("calc.py", "x = 1", "    x = 1"));
        assert!(!margin_whitespace("calc.py", "x = 1", " x = 1 "));
        assert!(!margin_whitespace(
            "src/main.rs",
            "let value = 1;",
            "let  value = 1;"
        ));
        assert!(!margin_whitespace(
            "src/main.rs",
            "let value = 1;",
            "let value = 1;\r"
        ));
        assert!(!margin_whitespace("src/main.rs", "    ", "let value = 1;"));
        assert!(!margin_whitespace("notes.txt", "hello", "hello "));
        assert!(!margin_whitespace("notes.txt", "hello", "  hello"));
        assert!(!margin_whitespace(
            "main.rs.bak",
            "let value = 1;",
            "  let value = 1;"
        ));
    }
}
