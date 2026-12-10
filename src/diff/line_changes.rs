//! Identifying and classifying changes at the line level.

use super::import_line::import_move;
use super::span_changes::constant::{boolean_constant, integer_constant};
use super::span_changes::whitespace::{
    leading_ascii_blank, line_whitespace, only_ascii_blank, LineWhitespace,
};
use super::span_changes::{
    classify_spans, expression_change, find_spans, record, record_line_parts,
};
use crate::change::{
    disambiguate_file, merge_identifier_spans, merge_import_spans, Change, ChangeList,
    ConstantChanged, ExpressionChanged, IdentifierRenamed, ImportMoved, LineAdded, LineModified,
    LineRemoved, Scope, WhitespaceAdded, WhitespaceRemoved,
};
use crate::dialect::{dialect_for_path, BlockEdge, Dialect, Family};
use crate::Strings;

/// Line records for two copies of one file, when both copies are text.
///
/// `Ok(None)` means a copy is not text.
/// An empty list means the lines match. `file` is the scope those records share.
/// A scope that is not one file is an error. When `new_classifier` is set, each
/// paired line is classified from its changed spans.
pub(crate) fn text_line_changes(
    file: &Scope,
    before: &[u8],
    after: &[u8],
    new_classifier: bool,
) -> Result<Option<ChangeList>, String> {
    let (Ok(before_text), Ok(after_text)) =
        (std::str::from_utf8(before), std::str::from_utf8(after))
    else {
        return Ok(None);
    };
    Ok(Some(line_changes(
        file,
        before_text,
        after_text,
        new_classifier,
    )?))
}

/// Line additions, removals, and modifications between two copies of one text file.
///
/// The copies are split into lines, and one longest common subsequence picks the
/// lines that stayed. A walk along those matches turns each gap into a hunk.
/// Lines in a hunk pair from the top into modifications. When `new_classifier`
/// is set, each of those lines is classified from its changed spans. Otherwise
/// a modification is classified as follows. A modification whose
/// only difference is inserted spaces or tabs is `whitespace-added`. One whose
/// only difference is deleted spaces or tabs is `whitespace-removed`. The
/// record names that old line, the character where the edit starts, and either
/// the inserted text or how many characters were removed. A line that also
/// changes something else is not split into a whitespace span yet. Replacing
/// spaces with tabs stays a line modification. A modification whose
/// only change is one identifier, occurring once on the old line, is an
/// identifier rename. A changed span of that line is widened to
/// the token that contains it. One such span is a constant change when it is
/// a boolean value or an integer outside a string and a comment, and an
/// identifier rename when it is one name. A leading `-` is part of the integer
/// when it starts the number. ANSI C lists no boolean values, so those
/// words stay names. Several changed spans stay a line modification, unless
/// both lines start with one of the dialect's import keywords and replacing
/// the old import path produces the new line. That edit is an import move.
/// The name is the text after the keyword, without a trailing semicolon or a
/// trailing line comment.
/// An added or removed line is a full-line comment when that line opens with
/// the dialect's line comment. A modification is one when
/// both the old line and the new line do. A file with no dialect is never a
/// comment. An added or removed line is blank when it holds only ASCII spaces
/// and tabs. A modification is margin whitespace when the dialect's reader
/// treats the difference as formatting. Leftover old lines were removed, and
/// leftover new lines were added.
///
/// Each record carries `old` and `new`. `old` is a line in the old file. For an
/// added line it is the old line the text is inserted before, or one past the
/// last old line when the text is appended. `new` is a line in the new file.
/// For a removed line it is the new line that follows the removal, or one past
/// the last new line when the removal is at the end. An identifier rename
/// records its old line in the scope, as `path:line`. A constant change does
/// the same. A line scope that would not say which text changed names the
/// characters, as `path:line(start-end)`. That is more than one change of the
/// same kind, or one change whose text is repeated. Those numbers count Rust
/// characters: `start` is where the text starts and `end` is the character
/// just past it. Renames of one name in
/// that file become `path:start-end` when every occurrence of the old name
/// between them is one of those renames. A word change whose original text
/// and updated text are that old name and new name counts as one of them.
/// The merged run does not record `new`. A word with no rename of that text
/// stays a word change. Import moves of one import join the same way.
/// The records are ordered by
/// `old`, then `new`, which walks the file from the top. Apply rebuilds the
/// file from the old positions, so that order is for reading.
pub(crate) fn line_changes(
    file: &Scope,
    before: &str,
    after: &str,
    new_classifier: bool,
) -> Result<ChangeList, String> {
    let old_lines = split_text(before);
    let new_lines = split_text(after);
    let matches = longest_common_subsequence(&old_lines.lines, &new_lines.lines);
    let mut changes = ChangeList::new();
    for hunk in hunks(&old_lines.lines, &new_lines.lines, &matches) {
        changes.append(changes_in_hunk(file, &hunk, new_classifier)?);
    }
    changes.sort_by_line();
    merge_identifier_spans(file, &old_lines.lines, &mut changes)?;
    merge_import_spans(file, &old_lines.lines, &mut changes)?;
    disambiguate_file(&mut changes, file.path(), &old_lines.lines);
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
    old_index: usize,
    new_index: usize,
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
fn longest_common_subsequence(old_lines: &[String], new_lines: &[String]) -> Vec<CommonLine> {
    let lengths = common_lengths(old_lines, new_lines);
    recover_common_lines(old_lines, new_lines, &lengths)
}

/// How long the common subsequence is for every prefix of the two copies.
///
/// `lengths[old][new]` is that length for the first `old` lines and the first
/// `new` lines. The bottom-right cell is both copies taken whole.
pub(in crate::diff) fn common_lengths(
    old_lines: &[String],
    new_lines: &[String],
) -> Vec<Vec<usize>> {
    let mut lengths = vec![vec![0; new_lines.len() + 1]; old_lines.len() + 1];
    for old_index in 0..old_lines.len() {
        for new_index in 0..new_lines.len() {
            lengths[old_index + 1][new_index + 1] = if old_lines[old_index] == new_lines[new_index]
            {
                lengths[old_index][new_index] + 1
            } else {
                lengths[old_index][new_index + 1].max(lengths[old_index + 1][new_index])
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
    old_lines: &[String],
    new_lines: &[String],
    lengths: &[Vec<usize>],
) -> Vec<CommonLine> {
    let mut matched = Vec::new();
    let mut old_index = old_lines.len();
    let mut new_index = new_lines.len();
    while old_index > 0 && new_index > 0 {
        let same = old_lines[old_index - 1] == new_lines[new_index - 1];
        let length = lengths[old_index][new_index];
        if same && lengths[old_index][new_index - 1] == length {
            new_index -= 1;
        } else if same && lengths[old_index - 1][new_index] == length {
            old_index -= 1;
        } else if same {
            matched.push(CommonLine {
                old_index: old_index - 1,
                new_index: new_index - 1,
            });
            old_index -= 1;
            new_index -= 1;
        } else if lengths[old_index - 1][new_index] >= lengths[old_index][new_index - 1] {
            old_index -= 1;
        } else {
            new_index -= 1;
        }
    }
    matched.reverse();
    matched
}

/// Old and new lines that sit in one gap between common lines.
///
/// `next_old_line` and `next_new_line` are the 1-based lines just after the gap.
/// An addition is inserted before `next_old_line`. A removal is followed by
/// `next_new_line`. Either one is one past the end when the gap reaches the end.
struct Hunk {
    old_lines: Vec<IndexedLine>,
    new_lines: Vec<IndexedLine>,
    next_old_line: usize,
    next_new_line: usize,
}

struct IndexedLine {
    index: usize,
    text: String,
}

/// The gaps between matched lines, including anything before the first match and after the last.
fn hunks(old_lines: &[String], new_lines: &[String], matches: &[CommonLine]) -> Vec<Hunk> {
    let mut found = Vec::new();
    let mut old_index = 0;
    let mut new_index = 0;
    for common in matches {
        push_hunk(
            &mut found,
            old_lines,
            new_lines,
            old_index,
            common.old_index,
            new_index,
            common.new_index,
        );
        old_index = common.old_index + 1;
        new_index = common.new_index + 1;
    }
    push_hunk(
        &mut found,
        old_lines,
        new_lines,
        old_index,
        old_lines.len(),
        new_index,
        new_lines.len(),
    );
    found
}

fn push_hunk(
    hunks: &mut Vec<Hunk>,
    old_lines: &[String],
    new_lines: &[String],
    old_from: usize,
    old_to: usize,
    new_from: usize,
    new_to: usize,
) {
    if old_from == old_to && new_from == new_to {
        return;
    }
    hunks.push(Hunk {
        old_lines: indexed(old_lines, old_from, old_to),
        new_lines: indexed(new_lines, new_from, new_to),
        next_old_line: old_to + 1,
        next_new_line: new_to + 1,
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
/// Pairing runs from the top of the hunk. A line left over on the old side was
/// removed. A line left over on the new side was added. A blank line, empty
/// or holding only ASCII spaces and tabs, is whitespace when the file has a
/// dialect. When `new_classifier` is set, a paired line is classified from its
/// changed spans.
fn changes_in_hunk(file: &Scope, hunk: &Hunk, new_classifier: bool) -> Result<ChangeList, String> {
    let path = file.path();
    let paired = hunk.old_lines.len().min(hunk.new_lines.len());
    let mut changes = ChangeList::new();
    for offset in 0..paired {
        let old = hunk.old_lines[offset].index + 1;
        let new = hunk.new_lines[offset].index + 1;
        let old_text = &hunk.old_lines[offset].text;
        let new_text = &hunk.new_lines[offset].text;
        if new_classifier {
            classify_line_spans(&mut changes, file, old, new, old_text, new_text)?;
        } else {
            classify_line_change(&mut changes, file, old, new, old_text, new_text)?;
        }
    }
    for line in &hunk.old_lines[paired..] {
        changes.add(LineRemoved::new(
            file.clone(),
            line.index + 1,
            hunk.next_new_line,
            line.text.clone(),
            full_line_comment(path, &line.text),
            blank_line(path, &line.text),
        ));
    }
    for line in &hunk.new_lines[paired..] {
        changes.add(LineAdded::new(
            file.clone(),
            hunk.next_old_line,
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
    old: usize,
    new: usize,
    old_text: &str,
    new_text: &str,
) -> Result<(), String> {
    let scope = file
        .at_lines(old, old)
        .map_err(|scope| scope.tighten_error("tighten to old lines"))?;
    changes.append(classify_spans(old_text, new_text, &scope, new));
    Ok(())
}

/// Picks the change record for one paired line and adds it to the change list.
fn classify_line_change(
    changes: &mut ChangeList,
    file: &Scope,
    old: usize,
    new: usize,
    old_text: &str,
    new_text: &str,
) -> Result<(), String> {
    let classifiers = [
        whitespace,
        identifier_rename,
        integer_constant_changed,
        boolean_constant_changed,
        import_moved,
        expression_changed,
    ];
    for change in classifiers {
        if let Some(record) = change(file, old, new, old_text, new_text)? {
            changes.add_record(record);
            return Ok(());
        }
    }
    let path = file.path();
    let found = find_spans(path, old_text, new_text);
    if let [span] = found.as_slice() {
        if record(changes, file, old, new, span)? {
            return Ok(());
        }
    }
    if !stays_a_line_modification(path, old_text, new_text)
        && record_line_parts(changes, file, old, new, old_text, new_text)?
    {
        return Ok(());
    }
    changes.add(LineModified::new(
        file.clone(),
        old,
        new,
        new_text.to_string(),
        full_line_comment(path, old_text) && full_line_comment(path, new_text),
        margin_whitespace(path, old_text, new_text),
    ));
    Ok(())
}

/// The whitespace record for one paired line, when inserted or deleted
/// spaces and tabs are the whole edit.
fn whitespace(
    file: &Scope,
    old: usize,
    new: usize,
    old_text: &str,
    new_text: &str,
) -> Result<Option<Box<dyn Change>>, String> {
    let Some(edit) = line_whitespace(old_text, new_text) else {
        return Ok(None);
    };
    let span = file
        .at_lines(old, old)
        .map_err(|scope| scope.tighten_error("tighten to old lines"))?;
    let record: Box<dyn Change> = match edit {
        LineWhitespace::Added { start, text } => {
            Box::new(WhitespaceAdded::new(span, new, start, text))
        }
        LineWhitespace::Removed { start, count } => {
            Box::new(WhitespaceRemoved::new(span, new, start, count))
        }
    };
    Ok(Some(record))
}

/// The identifier rename for one paired line, when one renamed name is the
/// whole edit.
fn identifier_rename(
    file: &Scope,
    old: usize,
    new: usize,
    old_text: &str,
    new_text: &str,
) -> Result<Option<Box<dyn Change>>, String> {
    let Some(rename) =
        super::span_changes::identifier::identifier_rename(file.path(), old_text, new_text)
    else {
        return Ok(None);
    };
    let span = file
        .at_lines(old, old)
        .map_err(|scope| scope.tighten_error("tighten to old lines"))?;
    Ok(Some(Box::new(IdentifierRenamed::new(
        span,
        new,
        rename.oldname,
        rename.newname,
        rename.position,
    ))))
}

/// The integer constant change for one paired line, when that integer is the whole edit.
fn integer_constant_changed(
    file: &Scope,
    old: usize,
    new: usize,
    old_text: &str,
    new_text: &str,
) -> Result<Option<Box<dyn Change>>, String> {
    let Some(constant) = integer_constant(file.path(), old_text, new_text) else {
        return Ok(None);
    };
    Ok(Some(constant_record(
        file,
        old,
        new,
        constant.old_value,
        constant.new_value,
        constant.position,
    )?))
}

/// One boolean value replaced by another on a paired line, when that replacement is the whole edit.
fn boolean_constant_changed(
    file: &Scope,
    old: usize,
    new: usize,
    old_text: &str,
    new_text: &str,
) -> Result<Option<Box<dyn Change>>, String> {
    let Some(constant) = boolean_constant(file.path(), old_text, new_text) else {
        return Ok(None);
    };
    Ok(Some(constant_record(
        file,
        old,
        new,
        constant.old_value,
        constant.new_value,
        constant.position,
    )?))
}

/// The constant-changed record for one integer or boolean on the old line.
///
/// `position` is the byte offset where that constant starts on the old line.
fn constant_record(
    file: &Scope,
    old: usize,
    new: usize,
    old_value: String,
    new_value: String,
    position: usize,
) -> Result<Box<dyn Change>, String> {
    let span = file
        .at_lines(old, old)
        .map_err(|scope| scope.tighten_error("tighten to old lines"))?;
    Ok(Box::new(
        ConstantChanged::new(span, new, old_value, new_value).at(position),
    ))
}

/// The import move for one paired line, when replacing the import path is the whole edit.
fn import_moved(
    file: &Scope,
    old: usize,
    new: usize,
    old_text: &str,
    new_text: &str,
) -> Result<Option<Box<dyn Change>>, String> {
    let Some((old_path, new_path)) = import_move(file.path(), old_text, new_text) else {
        return Ok(None);
    };
    let span = file
        .at_lines(old, old)
        .map_err(|scope| scope.tighten_error("tighten to old lines"))?;
    Ok(Some(Box::new(ImportMoved::new(
        span, new, old_path, new_path,
    ))))
}

/// The expression change for one paired line, when one expression is the whole edit.
fn expression_changed(
    file: &Scope,
    old: usize,
    new: usize,
    old_text: &str,
    new_text: &str,
) -> Result<Option<Box<dyn Change>>, String> {
    if stays_a_line_modification(file.path(), old_text, new_text) {
        return Ok(None);
    }
    let Some(edit) = expression_change(file.path(), old_text, new_text) else {
        return Ok(None);
    };
    let span = file
        .at_lines(old, old)
        .map_err(|scope| scope.tighten_error("tighten to old lines"))?;
    Ok(Some(Box::new(
        ExpressionChanged::new(span, new, edit.old_text, edit.new_text).at(edit.position),
    )))
}

/// Whether this paired line stays a line modification.
///
/// A comment, insignificant whitespace, and a Python indent change are not
/// expressions. A file with no dialect has nothing to split.
fn stays_a_line_modification(path: &str, old_line: &str, new_line: &str) -> bool {
    dialect_for_path(path).is_none()
        || (full_line_comment(path, old_line) && full_line_comment(path, new_line))
        || margin_whitespace(path, old_line, new_line)
        || leading_indent_only(path, old_line, new_line)
}

/// Whether only the leading indent changed, in a dialect that marks blocks that way.
///
/// Python is that dialect. The indent is a block boundary, so the line stays
/// a line modification.
fn leading_indent_only(path: &str, old_line: &str, new_line: &str) -> bool {
    let Some(dialect) = dialect_for_path(path) else {
        return false;
    };
    if dialect.block_start != BlockEdge::Indentation {
        return false;
    }
    let old_indent = leading_ascii_blank(old_line);
    let new_indent = leading_ascii_blank(new_line);
    old_line[old_indent.len()..] == new_line[new_indent.len()..]
        && old_indent.len() != new_indent.len()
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

/// Whether changing `old_line` into `new_line` touches only an insignificant margin.
///
/// The dialect's reader decides. In the C family, braces mark the block, so
/// indentation is formatting. In Python, a leading indent change is a block
/// boundary. Trailing space is insignificant in either reader. A file with no
/// dialect is not whitespace. A carriage return stays part of the line.
pub(crate) fn margin_whitespace(path: &str, old_line: &str, new_line: &str) -> bool {
    let Some(dialect) = dialect_for_path(path) else {
        return false;
    };
    match dialect.family {
        Family::CFamily => crate::family::c_family::margin_whitespace(old_line, new_line),
        Family::Python => crate::family::python::margin_whitespace(dialect, old_line, new_line),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        blank_line, full_line_comment, introduces_line_comment, line_changes, margin_whitespace,
    };
    use crate::change::{ChangeList, Scope};
    use crate::dialect::{ANSI_C, JAVASCRIPT, PYTHON, RUST};
    use crate::filesystem::{FileSystem, MemoryFileSystem};

    /// The file after the change list is applied to `old`.
    fn applied(path: &str, old: &str, changes: &ChangeList) -> String {
        let fs = MemoryFileSystem::new();
        let file = Path::new(path);
        if let Some(parent) = file.parent() {
            if !parent.as_os_str().is_empty() {
                fs.create_dir(parent).unwrap();
            }
        }
        fs.write(file, old.as_bytes()).unwrap();
        let document = crate::semdif::document(changes);
        crate::apply::apply_document(&fs, &document, Path::new("."), false).expect("apply");
        String::from_utf8(fs.read(file).unwrap()).expect("utf-8")
    }

    fn has_kind(changes: &ChangeList, kind: &str) -> bool {
        (0..changes.len()).any(|index| changes[index].kind() == kind)
    }

    /// A comment word of the rename's text is included in the rename, and apply
    /// changes that comment.
    #[test]
    fn a_comment_word_of_the_same_text_joins_the_renames_and_applies() {
        let old = "fn foo() {}\n// foo\nfn foo() {}\n";
        let new = "fn bar() {}\n// bar\nfn bar() {}\n";
        let changes = line_changes(&Scope::file("src/main.rs"), old, new, true).expect("lines");

        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].kind(), "identifier-renamed");
        assert_eq!(changes[0].scope(), "src/main.rs:1-3");
        assert_eq!(applied("src/main.rs", old, &changes), new);
    }

    /// A comment word of different text stays a word change. Apply changes both.
    #[test]
    fn a_comment_word_of_different_text_stays_and_applies() {
        let old = "fn foo() {}\n// keep\nfn foo() {}\n";
        let new = "fn bar() {}\n// kept\nfn bar() {}\n";
        let changes = line_changes(&Scope::file("src/main.rs"), old, new, true).expect("lines");

        assert_eq!(changes.len(), 2);
        assert!(has_kind(&changes, "identifier-renamed"));
        assert!(has_kind(&changes, "word-changed"));
        assert_eq!(changes[0].scope(), "src/main.rs:1-3");
        assert_eq!(applied("src/main.rs", old, &changes), new);
    }

    /// The name and the same word on one line stay two changes. Apply changes both.
    #[test]
    fn a_string_beside_its_rename_stays_a_word_and_applies() {
        let old = "let foo = \"foo\";\n";
        let new = "let bar = \"bar\";\n";
        let changes = line_changes(&Scope::file("src/main.rs"), old, new, true).expect("lines");

        assert_eq!(changes.len(), 2);
        assert!(has_kind(&changes, "identifier-renamed"));
        assert!(has_kind(&changes, "word-changed"));
        assert_eq!(applied("src/main.rs", old, &changes), new);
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
