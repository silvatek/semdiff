//! The change records read from a semdif file.

use std::collections::BTreeMap;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;

use super::write::BINARY_ENCODING;

use crate::change::{
    ChangeList, ConstantChanged, DirectoryChange, ExpressionChanged, FileAdded, FileChanged,
    FileDeleted, FileMoved, FileRenamed, IdentifierRenamed, ImportMoved, LineAdded, LineModified,
    LineRemoved, NamedBlockAdded, NamedBlockRemoved, Scope, WhitespaceAdded, WhitespaceRemoved,
    WordChanged,
};
use crate::dialect::BlockCategory;
use crate::diff::span_changes::constant::{is_boolean, is_integer};
use crate::diff::span_changes::whitespace::only_ascii_blank;

/// The changes recorded in a semdif file.
///
/// The header and the summary are not needed to replay the edits. A change
/// whose kind is not known is rejected so an unsupported edit is not skipped.
pub(crate) fn parse_changes(document: &str) -> Result<ChangeList, String> {
    let mut lines = document.lines();
    if !lines.any(|line| line.trim() == "changes:") {
        return Ok(ChangeList::new());
    }
    let mut found = ChangeList::new();
    let mut record: Option<PartialChange> = None;
    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("- ") {
            if let Some(done) = record.take() {
                done.finish(&mut found)?;
            }
            record = Some(PartialChange::start(rest)?);
            continue;
        }
        let record = record
            .as_mut()
            .ok_or_else(|| format!("unexpected field in semdif: {trimmed}"))?;
        record.read(trimmed)?;
    }
    if let Some(done) = record {
        done.finish(&mut found)?;
    }
    Ok(found)
}

/// Fields of one change record, gathered before its kind is known.
struct PartialChange {
    scope: String,
    kind: String,
    fields: BTreeMap<String, String>,
}

impl PartialChange {
    fn start(text: &str) -> Result<Self, String> {
        let mut record = Self {
            scope: String::new(),
            kind: String::new(),
            fields: BTreeMap::new(),
        };
        record.read(text)?;
        Ok(record)
    }

    fn read(&mut self, text: &str) -> Result<(), String> {
        let (key, value) = super::quote::field(text)?;
        match key.as_str() {
            "scope" => self.scope = value,
            "type" => self.kind = value,
            "details" => {}
            other => {
                self.fields.insert(other.to_string(), value);
            }
        }
        Ok(())
    }

    fn finish(self, changes: &mut ChangeList) -> Result<(), String> {
        if self.scope.is_empty() {
            return Err("change is missing a scope".to_string());
        }
        if self.kind.is_empty() {
            return Err("change is missing a type".to_string());
        }
        let parsers: &[(&str, Parser)] = &[
            ("file-renamed", parse_file_renamed),
            ("file-moved", parse_file_moved),
            ("file-deleted", parse_file_deleted),
            ("file-added", parse_file_added),
            ("file-changed", file_changed),
            ("line-added", parse_line_added),
            ("named-block-added", parse_named_block_added),
            ("named-block-removed", parse_named_block_removed),
            ("line-removed", parse_line_removed),
            ("line-modified", parse_line_modified),
            ("identifier-renamed", parse_identifier_renamed),
            ("import-moved", parse_import_moved),
            ("constant-changed", parse_constant_changed),
            ("expression-changed", parse_expression_changed),
            ("word-changed", parse_word_changed),
            ("whitespace-added", parse_whitespace_added),
            ("whitespace-removed", parse_whitespace_removed),
            ("directory-added", parse_directory_added),
            ("directory-deleted", parse_directory_deleted),
        ];
        let scope = Scope::parse(&self.scope)?;
        match parsers.iter().find(|(kind, _)| *kind == self.kind) {
            Some((_, parse)) => parse(changes, scope, self.fields),
            None => Err(format!("unknown change type {}", self.kind)),
        }
    }
}

type Parser = fn(&mut ChangeList, Scope, BTreeMap<String, String>) -> Result<(), String>;

fn parse_file_renamed(
    changes: &mut ChangeList,
    scope: Scope,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    changes.add(FileRenamed {
        scope,
        from: required(&fields, "from", "file-renamed")?,
        to: required(&fields, "to", "file-renamed")?,
        hash: required_hash(&fields, "hash", "file-renamed")?,
    });
    Ok(())
}

fn parse_file_moved(
    changes: &mut ChangeList,
    scope: Scope,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    changes.add(FileMoved {
        scope,
        from: required(&fields, "from", "file-moved")?,
        to: required(&fields, "to", "file-moved")?,
        hash: required_hash(&fields, "hash", "file-moved")?,
    });
    Ok(())
}

fn parse_file_deleted(
    changes: &mut ChangeList,
    scope: Scope,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    changes.add(FileDeleted {
        scope,
        path: required(&fields, "path", "file-deleted")?,
        hash: required_hash(&fields, "hash", "file-deleted")?,
    });
    Ok(())
}

fn parse_file_added(
    changes: &mut ChangeList,
    scope: Scope,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    changes.add(FileAdded {
        scope,
        path: required(&fields, "path", "file-added")?,
        hash: required_hash(&fields, "hash", "file-added")?,
        contents: stored_bytes(&fields, "file-added")?,
    });
    Ok(())
}

fn parse_line_added(
    changes: &mut ChangeList,
    scope: Scope,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let text = required(&fields, "text", "line-added")?;
    expect_added_lines(&fields, &text, "line-added")?;
    changes.add(LineAdded::new(
        scope,
        required_line(&fields, "old", "line-added")?,
        required_line(&fields, "new", "line-added")?,
        text,
        comment_flag(&fields, "line-added")?,
        whitespace_flag(&fields, "line-added")?,
    ));
    Ok(())
}

fn parse_named_block_added(
    changes: &mut ChangeList,
    scope: Scope,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let text = required(&fields, "text", "named-block-added")?;
    expect_added_lines(&fields, &text, "named-block-added")?;
    changes.add(NamedBlockAdded::new(
        scope,
        required_line(&fields, "old", "named-block-added")?,
        required_line(&fields, "new", "named-block-added")?,
        text,
        required_category(&fields, "named-block-added")?,
        required_name(&fields, "named-block-added")?,
    ));
    Ok(())
}

fn parse_named_block_removed(
    changes: &mut ChangeList,
    scope: Scope,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let old = required_line(&fields, "old", "named-block-removed")?;
    let text = required(&fields, "text", "named-block-removed")?;
    expect_removed_lines(&fields, old, &text, "named-block-removed")?;
    changes.add(NamedBlockRemoved::new(
        scope,
        old,
        required_line(&fields, "new", "named-block-removed")?,
        text,
        required_category(&fields, "named-block-removed")?,
        required_name(&fields, "named-block-removed")?,
    ));
    Ok(())
}

/// The shared category recorded on a named-block addition.
///
/// The value has to be one of the categories every dialect shares. A missing
/// or unknown category is rejected.
fn required_category(
    fields: &BTreeMap<String, String>,
    kind: &str,
) -> Result<BlockCategory, String> {
    let text = required(fields, "category", kind)?;
    BlockCategory::parse(&text).ok_or_else(|| format!("{kind} has invalid category {text}"))
}

fn parse_line_removed(
    changes: &mut ChangeList,
    scope: Scope,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let old = required_line(&fields, "old", "line-removed")?;
    let text = required(&fields, "text", "line-removed")?;
    expect_removed_lines(&fields, old, &text, "line-removed")?;
    changes.add(LineRemoved::new(
        scope,
        old,
        required_line(&fields, "new", "line-removed")?,
        text,
        comment_flag(&fields, "line-removed")?,
        whitespace_flag(&fields, "line-removed")?,
    ));
    Ok(())
}

fn parse_line_modified(
    changes: &mut ChangeList,
    scope: Scope,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let text = required(&fields, "text", "line-modified")?;
    expect_modified_lines(&fields)?;
    changes.add(LineModified::new(
        scope,
        required_line(&fields, "old", "line-modified")?,
        required_line(&fields, "new", "line-modified")?,
        text,
        comment_flag(&fields, "line-modified")?,
        whitespace_flag(&fields, "line-modified")?,
    ));
    Ok(())
}

fn parse_identifier_renamed(
    changes: &mut ChangeList,
    scope: Scope,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    changes.add(IdentifierRenamed::recorded(
        scope,
        optional_line(&fields, "new", "identifier-renamed")?,
        required(&fields, "oldname", "identifier-renamed")?,
        required(&fields, "newname", "identifier-renamed")?,
        None,
    ));
    Ok(())
}

fn parse_import_moved(
    changes: &mut ChangeList,
    scope: Scope,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    changes.add(ImportMoved::recorded(
        scope,
        optional_line(&fields, "new", "import-moved")?,
        required(&fields, "oldPath", "import-moved")?,
        required(&fields, "newPath", "import-moved")?,
    ));
    Ok(())
}

fn parse_constant_changed(
    changes: &mut ChangeList,
    scope: Scope,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let old_value = required(&fields, "oldvalue", "constant-changed")?;
    let new_value = required(&fields, "newvalue", "constant-changed")?;
    if !constant_pair(scope.path(), &old_value, &new_value) {
        if !constant_value(scope.path(), &old_value) {
            return Err(format!("constant-changed has invalid oldvalue {old_value}"));
        }
        return Err(format!("constant-changed has invalid newvalue {new_value}"));
    }
    changes.add(ConstantChanged::new(
        scope,
        required_line(&fields, "new", "constant-changed")?,
        old_value,
        new_value,
    ));
    Ok(())
}

fn parse_expression_changed(
    changes: &mut ChangeList,
    scope: Scope,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let old_text = required(&fields, "oldtext", "expression-changed")?;
    let new_text = required(&fields, "newtext", "expression-changed")?;
    if old_text.is_empty() {
        return Err("expression-changed is missing old text".to_string());
    }
    if old_text == new_text {
        return Err("expression-changed has the same text".to_string());
    }
    changes.add(ExpressionChanged::new(
        scope,
        required_line(&fields, "new", "expression-changed")?,
        old_text,
        new_text,
    ));
    Ok(())
}

fn parse_word_changed(
    changes: &mut ChangeList,
    scope: Scope,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let original_text = required(&fields, "originaltext", "word-changed")?;
    let updated_text = required(&fields, "updatedtext", "word-changed")?;
    if original_text.is_empty() || updated_text.is_empty() {
        return Err("word-changed is missing a word".to_string());
    }
    if original_text == updated_text {
        return Err("word-changed has the same text".to_string());
    }
    changes.add(WordChanged::new(
        scope,
        required_line(&fields, "new", "word-changed")?,
        original_text,
        updated_text,
        recorded_flag(&fields, "word-changed", "inString")?,
        recorded_flag(&fields, "word-changed", "inComment")?,
    ));
    Ok(())
}

fn parse_whitespace_added(
    changes: &mut ChangeList,
    scope: Scope,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let text = required(&fields, "text", "whitespace-added")?;
    if text.is_empty() || !only_ascii_blank(&text) {
        return Err(format!("whitespace-added has invalid text {text}"));
    }
    changes.add(WhitespaceAdded::new(
        scope,
        required_line(&fields, "new", "whitespace-added")?,
        required_offset(&fields, "start", "whitespace-added")?,
        text,
    ));
    Ok(())
}

fn parse_whitespace_removed(
    changes: &mut ChangeList,
    scope: Scope,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let count = required_offset(&fields, "count", "whitespace-removed")?;
    if count == 0 {
        return Err("whitespace-removed has invalid count 0".to_string());
    }
    changes.add(WhitespaceRemoved::new(
        scope,
        required_line(&fields, "new", "whitespace-removed")?,
        required_offset(&fields, "start", "whitespace-removed")?,
        count,
    ));
    Ok(())
}

/// A byte offset recorded on a span.
///
/// Zero is the start of the line. A value that is not a whole number is rejected.
fn required_offset(
    fields: &BTreeMap<String, String>,
    key: &str,
    kind: &str,
) -> Result<usize, String> {
    let text = required(fields, key, kind)?;
    text.parse::<usize>()
        .map_err(|_| format!("{kind} has invalid {key} {text}"))
}

/// Whether both values are integers, or both are boolean spellings for `path`.
fn constant_pair(path: &str, old_value: &str, new_value: &str) -> bool {
    if is_integer(old_value) && is_integer(new_value) {
        return true;
    }
    is_boolean(path, old_value) && is_boolean(path, new_value)
}

/// Whether `text` is an integer or a boolean spelling for `path`.
fn constant_value(path: &str, text: &str) -> bool {
    is_integer(text) || is_boolean(path, text)
}

fn parse_directory_added(
    changes: &mut ChangeList,
    scope: Scope,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    changes.add(DirectoryChange::added(
        scope,
        required(&fields, "path", "directory-added")?,
    ));
    Ok(())
}

fn parse_directory_deleted(
    changes: &mut ChangeList,
    scope: Scope,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    changes.add(DirectoryChange::deleted(
        scope,
        required(&fields, "path", "directory-deleted")?,
    ));
    Ok(())
}

/// A `file-changed` change: the old and new hashes, or bytes that replace the file.
///
/// The file path is the change's scope. Hashes are `old` and `new`. A
/// replacement has `contents` instead. Both are the same change type.
fn file_changed(
    changes: &mut ChangeList,
    scope: Scope,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    if fields.contains_key("contents") {
        changes.add(FileChanged::contents(
            scope,
            stored_bytes(&fields, "file-changed")?,
        ));
        return Ok(());
    }
    changes.add(FileChanged::hashes(
        scope,
        required_hash(&fields, "old", "file-changed")?,
        required_hash(&fields, "new", "file-changed")?,
    ));
    Ok(())
}

/// A SHA-256 hex digest recorded on a change.
fn required_hash(
    fields: &BTreeMap<String, String>,
    key: &str,
    kind: &str,
) -> Result<String, String> {
    let text = required(fields, key, kind)?;
    let hex = text.to_ascii_lowercase();
    if hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        Ok(hex)
    } else {
        Err(format!("{kind} has invalid {key}"))
    }
}

/// The bytes recorded for a file, restored from the semdif value.
///
/// Text is stored directly. Encoded bytes are decoded so the file can be written
/// back unchanged.
fn stored_bytes(fields: &BTreeMap<String, String>, kind: &str) -> Result<Vec<u8>, String> {
    let contents = required(fields, "contents", kind)?;
    match fields.get("encoding").map(String::as_str) {
        None => Ok(contents.into_bytes()),
        Some(BINARY_ENCODING) => STANDARD
            .decode(contents)
            .map_err(|_| format!("{kind} contents are not valid {BINARY_ENCODING}")),
        Some(other) => Err(format!("{kind} has unsupported encoding {other}")),
    }
}

/// Checks that a removal's `lines` is the negative count of lines in `text`.
///
/// `lines: -1` removes one line. `lines: -2` removes two. The text holds
/// that many lines. `kind` is `line-removed` or `named-block-removed`.
fn expect_removed_lines(
    fields: &BTreeMap<String, String>,
    old: usize,
    text: &str,
    kind: &str,
) -> Result<(), String> {
    let lines = required_lines(fields, kind)?;
    if lines >= 0 {
        return Err(invalid_lines(kind, fields));
    }
    let count = lines
        .checked_neg()
        .ok_or_else(|| invalid_lines(kind, fields))? as usize;
    if text.split('\n').count() != count {
        return Err(invalid_lines(kind, fields));
    }
    old.checked_add(count - 1)
        .ok_or_else(|| invalid_lines(kind, fields))?;
    Ok(())
}

/// Checks that an addition's `lines` is the positive count of lines in `text`.
fn expect_added_lines(
    fields: &BTreeMap<String, String>,
    text: &str,
    kind: &str,
) -> Result<(), String> {
    let lines = required_lines(fields, kind)?;
    if lines <= 0 || text.split('\n').count() != lines as usize {
        return Err(invalid_lines(kind, fields));
    }
    Ok(())
}

/// The block name recorded on a named-block addition.
///
/// The name is the identifier that follows the dialect's keyword. An empty
/// name is rejected so apply is not asked to replay a block that has none.
fn required_name(fields: &BTreeMap<String, String>, kind: &str) -> Result<String, String> {
    let name = required(fields, "name", kind)?;
    if name.is_empty() {
        return Err(format!("{kind} has invalid name"));
    }
    Ok(name)
}

/// Checks that a modification's `lines` is zero.
///
/// The text holds the replacement lines. Several updated lines are still `+0`,
/// because a modification does not change how many lines the file has.
fn expect_modified_lines(fields: &BTreeMap<String, String>) -> Result<(), String> {
    let lines = required_lines(fields, "line-modified")?;
    if lines != 0 {
        return Err(invalid_lines("line-modified", fields));
    }
    Ok(())
}

fn required_lines(fields: &BTreeMap<String, String>, kind: &str) -> Result<isize, String> {
    let text = required(fields, "lines", kind)?;
    text.parse::<isize>()
        .map_err(|_| format!("{kind} has invalid lines {text}"))
}

fn invalid_lines(kind: &str, fields: &BTreeMap<String, String>) -> String {
    match fields.get("lines") {
        Some(text) => format!("{kind} has invalid lines {text}"),
        None => format!("{kind} is missing lines"),
    }
}

/// The `isComment` detail on a line change.
///
/// A full-line comment sets `true`. The attribute is left out when the change
/// is not a comment, so a missing value is false. An explicit `false` is the
/// same. Any other value is rejected.
fn comment_flag(fields: &BTreeMap<String, String>, kind: &str) -> Result<bool, String> {
    recorded_flag(fields, kind, "isComment")
}

/// The `isWhitespace` detail on a line change.
///
/// Insignificant whitespace sets `true`. The attribute is left out when the
/// change is not whitespace, so a missing value is false. An explicit `false`
/// is the same. Any other value is rejected. This is separate from
/// `isComment`, and a line may carry both.
fn whitespace_flag(fields: &BTreeMap<String, String>, kind: &str) -> Result<bool, String> {
    recorded_flag(fields, kind, "isWhitespace")
}

/// A boolean detail that defaults to false.
///
/// Missing and `false` are false. `true` is true. Any other value is rejected.
fn recorded_flag(
    fields: &BTreeMap<String, String>,
    kind: &str,
    name: &str,
) -> Result<bool, String> {
    match fields.get(name).map(String::as_str) {
        None | Some("false") => Ok(false),
        Some("true") => Ok(true),
        Some(other) => Err(format!("{kind} has invalid {name} {other}")),
    }
}

/// A 1-based line number when the record includes one.
///
/// A missing field is none. A value that is not a line number is rejected.
fn optional_line(
    fields: &BTreeMap<String, String>,
    key: &str,
    kind: &str,
) -> Result<Option<usize>, String> {
    if !fields.contains_key(key) {
        return Ok(None);
    }
    required_line(fields, key, kind).map(Some)
}

/// A 1-based line number recorded for a line change.
fn required_line(
    fields: &BTreeMap<String, String>,
    key: &str,
    kind: &str,
) -> Result<usize, String> {
    let text = required(fields, key, kind)?;
    match text.parse::<usize>() {
        Ok(line) if line >= 1 => Ok(line),
        _ => Err(format!("{kind} has invalid {key} {text}")),
    }
}

/// One detail that a change kind requires.
pub(super) fn required(
    fields: &BTreeMap<String, String>,
    key: &str,
    kind: &str,
) -> Result<String, String> {
    fields
        .get(key)
        .cloned()
        .ok_or_else(|| format!("{kind} is missing {key}"))
}
