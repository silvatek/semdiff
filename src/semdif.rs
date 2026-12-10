//! Code that reads or writes semdif files, including serialising and deserialising
//! change records.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::ExitCode;

use crate::change::{
    Change, ChangeList, CommentModified, ConstantChanged, DirectoryAdded, DirectoryDeleted,
    ExpressionChanged, FileAdded, FileChanged, FileDeleted, FileMoved, FileRenamed,
    IdentifierRenamed, ImportMoved, LineAdded, LineModified, LineRemoved, NamedBlockAdded,
    NamedBlockRemoved, Scope, ScopeKind, StringModified, WhitespaceAdded, WhitespaceRemoved,
};
use crate::dialect::BlockCategory;
use crate::diff::span_changes::constant::{is_boolean, is_integer};
use crate::diff::span_changes::whitespace::only_ascii_blank;
use crate::diff::Differences;
use crate::filesystem::FileSystem;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;

/// The semdif text for these changes, including the header.
pub(crate) fn document(changes: &ChangeList) -> String {
    semdif_document(env!("CARGO_PKG_VERSION"), &utc_timestamp(), changes)
}

/// Saves the semdif and lists the shared paths.
///
/// The semdif is the command's result. The listing shows which files were eligible
/// for comparison. A failure to save the semdif returns exit code 1. An output path
/// of `-` writes the semdif to standard output and the listing to standard error.
pub(crate) fn write_output(
    fs: &dyn FileSystem,
    output: &str,
    sources: &crate::Sources,
    differences: &Differences,
) -> ExitCode {
    let document = document(&differences.changes);
    if output == crate::args::STANDARD_STREAM {
        let mut stdout = io::stdout();
        if let Err(error) = stdout
            .write_all(document.as_bytes())
            .and_then(|()| stdout.flush())
        {
            eprintln!("cannot write {output}: {error}");
            return ExitCode::from(1);
        }
        report_comparison(&mut io::stderr(), sources, differences);
        return ExitCode::SUCCESS;
    }
    if let Err(error) = fs.write(Path::new(output), document.as_bytes()) {
        eprintln!("cannot write {output}: {error}");
        return ExitCode::from(1);
    }
    report_comparison(&mut io::stdout(), sources, differences);
    ExitCode::SUCCESS
}

/// The version, the two sources, and the paths that were compared.
///
/// The semdif is the data a later command reads. When that data is on standard
/// output, this listing uses standard error so a pipe stays a semdif.
fn report_comparison(out: &mut dyn Write, sources: &crate::Sources, differences: &Differences) {
    let _ = writeln!(out, "Semdiff {}", env!("CARGO_PKG_VERSION"));
    let _ = writeln!(out, "Comparing {} and {}", sources.left, sources.right);
    for path in &differences.paths {
        let _ = writeln!(out, "{path}");
    }
}

/// The semdif text for one comparison.
///
/// The header is always present. A comparison that found changes writes a
/// summary of those changes, then the changes. An unchanged pair does not
/// gain an empty change list.
fn semdif_document(version: &str, timestamp: &str, changes: &ChangeList) -> String {
    let mut document = header_document(version, timestamp);
    if changes.is_empty() {
        return document;
    }
    write_summary(&mut document, &summarize(changes));
    document.push_str("changes:\n");
    for change in changes {
        write_change(&mut document, change);
    }
    document
}

/// The counts written between the header and the changes.
///
/// `changes` is how many records the changes section holds. `files` is how
/// many distinct files those records name. `lines_added` and `lines_removed`
/// are the line counts those records already store.
pub(crate) struct Summary {
    pub(crate) changes: usize,
    pub(crate) files: usize,
    pub(crate) lines_added: usize,
    pub(crate) lines_removed: usize,
}

/// The values in a semdif header.
///
/// They name the tool version, when the file was written, and how hashes and
/// file bytes are encoded.
pub(crate) struct Header {
    pub(crate) semdiff: String,
    pub(crate) timestamp: String,
    pub(crate) hash: String,
    pub(crate) text_encoding: String,
    pub(crate) binary_encoding: String,
}

/// The header and summary that open a semdif file.
///
/// The header is always present. The summary is present when the comparison
/// recorded changes. The changes section is not part of this value.
pub(crate) struct Preamble {
    pub(crate) header: Header,
    pub(crate) summary: Option<Summary>,
}

/// Totals for the summary, taken from the change records.
fn summarize(changes: &ChangeList) -> Summary {
    let mut files = BTreeSet::new();
    let mut lines_added = 0;
    let mut lines_removed = 0;
    for change in changes {
        if let Some(file) = change.changed_file() {
            files.insert(file);
        }
        lines_added += change.lines_added();
        lines_removed += change.lines_removed();
    }
    Summary {
        changes: changes.len(),
        files: files.len(),
        lines_added,
        lines_removed,
    }
}

/// Writes the summary section.
fn write_summary(document: &mut String, summary: &Summary) {
    document.push_str("summary:\n");
    document.push_str(&format!("  changes: {}\n", summary.changes));
    document.push_str(&format!("  files: {}\n", summary.files));
    document.push_str(&format!("  lines-added: {}\n", summary.lines_added));
    document.push_str(&format!("  lines-removed: {}\n", summary.lines_removed));
}

fn write_change(document: &mut String, change: &dyn Change) {
    document.push_str(&format!("  - type: {}\n", change.kind()));
    document.push_str(&format!(
        "    scope: {}\n",
        yaml_string(change.scope().as_str())
    ));
    document.push_str("    details:\n");
    change.write_details(document);
}

/// One named detail whose value is quoted.
pub(crate) fn write_detail(document: &mut String, key: &str, value: &str) {
    document.push_str(&format!("      {key}: {}\n", yaml_string(value)));
}

/// One named detail whose value is already in the form the file should show.
pub(crate) fn write_plain(document: &mut String, key: &str, value: &str) {
    document.push_str(&format!("      {key}: {value}\n"));
}

/// The hash named in a semdif header.
///
/// File digests are SHA-256, written as lowercase hex. The header records that
/// choice with the comparison.
const HASH_ALGORITHM: &str = "sha256";

/// The text encoding named in a semdif header.
///
/// Quoted text in the file is UTF-8. A reader uses this to turn those values
/// back into text.
const TEXT_ENCODING: &str = "utf-8";

/// The binary encoding named in a semdif header.
///
/// Bytes that are not text cannot sit in a YAML string, so a change stores them
/// with this encoding. The same name is written on that change.
const BINARY_ENCODING: &str = "base64";

/// Stores one file's bytes inside the semdif.
///
/// Text stays in the record as a quoted value, with quotes and line breaks escaped so
/// they do not change the record. Bytes that are not text are encoded, because a YAML
/// text value cannot hold them, and the original bytes still have to be restored.
pub(crate) fn write_file_contents(document: &mut String, contents: &[u8]) {
    match std::str::from_utf8(contents) {
        Ok(text) => {
            document.push_str(&format!("      contents: {}\n", yaml_string(text)));
        }
        Err(_) => {
            document.push_str(&format!("      encoding: \"{BINARY_ENCODING}\"\n"));
            document.push_str(&format!(
                "      contents: {}\n",
                yaml_string(&STANDARD.encode(contents))
            ));
        }
    }
}

/// The header that identifies a semdif file.
///
/// It records which tool version produced the file, the UTC time it was produced,
/// the hash used for file contents, the encoding of text, and the encoding of
/// bytes that are not text.
fn header_document(version: &str, timestamp: &str) -> String {
    format!(
        "\
header:
  semdiff: \"{version}\"
  timestamp: \"{timestamp}\"
  hash: \"{HASH_ALGORITHM}\"
  text-encoding: \"{TEXT_ENCODING}\"
  binary-encoding: \"{BINARY_ENCODING}\"
"
    )
}

/// A YAML-safe form of a text value.
///
/// Paths and file contents must stay literal when they are written into the semdif
/// file, including when the text contains quotes or line breaks.
fn yaml_string(value: &str) -> String {
    let mut escaped = String::from("\"");
    for character in value.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            c if (c as u32) < 0x20 || matches!(c, '\u{0085}' | '\u{2028}' | '\u{2029}') => {
                escaped.push_str(&format!("\\u{code:04x}", code = c as u32));
            }
            c => escaped.push(c),
        }
    }
    escaped.push('"');
    escaped
}

/// The UTC time to record in a semdif header.
///
/// Readers can see when the file was produced without depending on a local timezone.
fn utc_timestamp() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// The semdif text from a file, or from standard input when `path` is `-`.
///
/// A path of `-` is the standard stream, so that path need not exist.
pub(crate) fn read_document(fs: &dyn FileSystem, path: &str) -> Result<String, String> {
    if path == crate::args::STANDARD_STREAM {
        let mut document = String::new();
        io::stdin()
            .read_to_string(&mut document)
            .map_err(|error| format!("cannot read {path}: {error}"))?;
        return Ok(document);
    }
    fs.read_text(Path::new(path))
        .map_err(|error| format!("cannot read {path}: {error}"))
}

/// The header and summary of a semdif.
///
/// The changes section is left unread. An unchanged comparison has no summary,
/// and that absence is `None`. A field the header or summary does not use is
/// ignored.
pub(crate) fn parse_preamble(document: &str) -> Result<Preamble, String> {
    let mut lines = document.lines().peekable();
    skip_blank(&mut lines);
    expect_header(&mut lines)?;
    let header = header_from(&read_fields(&mut lines, "header")?)?;
    let summary = read_summary(&mut lines)?;
    Ok(Preamble { header, summary })
}

/// The remaining lines of a semdif, with one line of lookahead.
type SemdifLines<'a> = std::iter::Peekable<std::str::Lines<'a>>;

/// Drops blank lines so the next line is a section or a field.
fn skip_blank(lines: &mut SemdifLines<'_>) {
    while lines.peek().is_some_and(|line| line.trim().is_empty()) {
        lines.next();
    }
}

/// Requires the next line to open the header.
fn expect_header(lines: &mut SemdifLines<'_>) -> Result<(), String> {
    let Some(line) = lines.next() else {
        return Err("semdif is missing a header".to_string());
    };
    if line.trim() == "header:" {
        return Ok(());
    }
    Err(unexpected_line(line))
}

/// The summary section, when the semdif has one.
///
/// A `changes:` section or the end of the file means there is no summary.
fn read_summary(lines: &mut SemdifLines<'_>) -> Result<Option<Summary>, String> {
    let Some(line) = lines.peek().copied() else {
        return Ok(None);
    };
    match line.trim() {
        "summary:" => {
            lines.next();
            let summary = summary_from(&read_fields(lines, "summary")?)?;
            expect_changes_or_end(lines)?;
            Ok(Some(summary))
        }
        "changes:" => Ok(None),
        _ => Err(unexpected_line(line)),
    }
}

/// After the summary, the file may start the changes or end.
fn expect_changes_or_end(lines: &mut SemdifLines<'_>) -> Result<(), String> {
    match lines.peek().copied() {
        None => Ok(()),
        Some(line) if line.trim() == "changes:" => Ok(()),
        Some(line) => Err(unexpected_line(line)),
    }
}

/// A line that is not the section this reader expected.
fn unexpected_line(line: &str) -> String {
    let trimmed = line.trim();
    if indented(line) {
        format!("unexpected field in semdif: {trimmed}")
    } else {
        format!("unexpected section in semdif: {trimmed}")
    }
}

/// Whether a line is a field rather than a section name.
fn indented(line: &str) -> bool {
    line.starts_with(' ') || line.starts_with('\t')
}

/// The fields of one section, up to the next section name.
fn read_fields(
    lines: &mut SemdifLines<'_>,
    section: &str,
) -> Result<BTreeMap<String, String>, String> {
    let mut fields = BTreeMap::new();
    loop {
        let Some(line) = lines.peek() else {
            break;
        };
        if line.trim().is_empty() {
            lines.next();
            continue;
        }
        if !indented(line) {
            break;
        }
        let line = lines.next().expect("the peeked line is still there");
        store_field(&mut fields, line.trim(), section)?;
    }
    Ok(fields)
}

/// Stores one field, rejecting a second copy of the same name.
fn store_field(
    fields: &mut BTreeMap<String, String>,
    text: &str,
    section: &str,
) -> Result<(), String> {
    let (key, value) = field(text)?;
    if fields.contains_key(&key) {
        return Err(format!("{section} has duplicate {key}"));
    }
    fields.insert(key, value);
    Ok(())
}

/// The header recorded at the top of the semdif.
fn header_from(fields: &BTreeMap<String, String>) -> Result<Header, String> {
    Ok(Header {
        semdiff: required(fields, "semdiff", "header")?,
        timestamp: required(fields, "timestamp", "header")?,
        hash: required(fields, "hash", "header")?,
        text_encoding: required(fields, "text-encoding", "header")?,
        binary_encoding: required(fields, "binary-encoding", "header")?,
    })
}

/// The summary counts.
///
/// Each count is a non-negative integer, as the writer records it.
fn summary_from(fields: &BTreeMap<String, String>) -> Result<Summary, String> {
    Ok(Summary {
        changes: required_count(fields, "changes")?,
        files: required_count(fields, "files")?,
        lines_added: required_count(fields, "lines-added")?,
        lines_removed: required_count(fields, "lines-removed")?,
    })
}

/// One summary count.
fn required_count(fields: &BTreeMap<String, String>, key: &str) -> Result<usize, String> {
    let text = required(fields, key, "summary")?;
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!("summary has invalid {key} {text}"));
    }
    text.parse::<usize>()
        .map_err(|_| format!("summary has invalid {key} {text}"))
}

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
        let (key, value) = field(text)?;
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
            ("string-modified", parse_string_modified),
            ("comment-modified", parse_comment_modified),
            ("whitespace-added", parse_whitespace_added),
            ("whitespace-removed", parse_whitespace_removed),
            ("directory-added", parse_directory_added),
            ("directory-deleted", parse_directory_deleted),
        ];
        match parsers.iter().find(|(kind, _)| *kind == self.kind) {
            Some((_, parse)) => parse(changes, self.scope, self.fields),
            None => Err(format!("unknown change type {}", self.kind)),
        }
    }
}

type Parser = fn(&mut ChangeList, String, BTreeMap<String, String>) -> Result<(), String>;

/// The scope of a named-block record.
///
/// [`Scope::parse`] reads the text. A line span is rejected.
fn scope_for_named_block(scope: &str) -> Result<Scope, String> {
    let parsed = Scope::parse(scope)?;
    match parsed.kind() {
        ScopeKind::Global | ScopeKind::Directory | ScopeKind::File | ScopeKind::Block { .. } => {
            Ok(parsed)
        }
        ScopeKind::Lines { .. } | ScopeKind::Span { .. } => Err(format!(
            "named-block scope must be a path or a named block, not {parsed}"
        )),
    }
}

fn parse_file_renamed(
    changes: &mut ChangeList,
    scope: String,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    changes.add(FileRenamed {
        scope: Scope::parse(&scope)?,
        from: required(&fields, "from", "file-renamed")?,
        to: required(&fields, "to", "file-renamed")?,
        hash: required_hash(&fields, "hash", "file-renamed")?,
    });
    Ok(())
}

fn parse_file_moved(
    changes: &mut ChangeList,
    scope: String,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    changes.add(FileMoved {
        scope: Scope::parse(&scope)?,
        from: required(&fields, "from", "file-moved")?,
        to: required(&fields, "to", "file-moved")?,
        hash: required_hash(&fields, "hash", "file-moved")?,
    });
    Ok(())
}

fn parse_file_deleted(
    changes: &mut ChangeList,
    scope: String,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    changes.add(FileDeleted {
        scope: Scope::parse(&scope)?,
        path: required(&fields, "path", "file-deleted")?,
        hash: required_hash(&fields, "hash", "file-deleted")?,
    });
    Ok(())
}

fn parse_file_added(
    changes: &mut ChangeList,
    scope: String,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    changes.add(FileAdded {
        scope: Scope::parse(&scope)?,
        path: required(&fields, "path", "file-added")?,
        hash: required_hash(&fields, "hash", "file-added")?,
        contents: stored_bytes(&fields, "file-added")?,
    });
    Ok(())
}

fn parse_line_added(
    changes: &mut ChangeList,
    scope: String,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let text = required(&fields, "text", "line-added")?;
    expect_added_lines(&fields, &text, "line-added")?;
    changes.add(LineAdded::new(
        Scope::file(&scope),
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
    scope: String,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let text = required(&fields, "text", "named-block-added")?;
    expect_added_lines(&fields, &text, "named-block-added")?;
    changes.add(NamedBlockAdded::new(
        scope_for_named_block(&scope)?,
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
    scope: String,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let old = required_line(&fields, "old", "named-block-removed")?;
    let text = required(&fields, "text", "named-block-removed")?;
    expect_removed_lines(&fields, old, &text, "named-block-removed")?;
    changes.add(NamedBlockRemoved::new(
        scope_for_named_block(&scope)?,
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
    scope: String,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let old = required_line(&fields, "old", "line-removed")?;
    let text = required(&fields, "text", "line-removed")?;
    expect_removed_lines(&fields, old, &text, "line-removed")?;
    changes.add(LineRemoved::new(
        Scope::file(&scope),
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
    scope: String,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let text = required(&fields, "text", "line-modified")?;
    expect_modified_lines(&fields)?;
    changes.add(LineModified::new(
        Scope::file(&scope),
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
    scope: String,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let oldname = required(&fields, "oldname", "identifier-renamed")?;
    let newname = required(&fields, "newname", "identifier-renamed")?;
    let parsed = Scope::parse(&scope)?;
    match parsed.kind() {
        ScopeKind::Span { .. } | ScopeKind::Lines { .. } => {
            let new = if parsed.is_single() {
                Some(required_line(&fields, "new", "identifier-renamed")?)
            } else {
                None
            };
            changes.add(IdentifierRenamed::recorded(
                parsed, new, oldname, newname, None,
            ));
        }
        ScopeKind::Global | ScopeKind::Directory => {
            changes.add(IdentifierRenamed::directory(parsed, oldname, newname));
        }
        _ => {
            return Err(format!(
                "identifier-renamed scope must be a directory, lines, or a span, not {parsed}"
            ));
        }
    }
    Ok(())
}

fn parse_import_moved(
    changes: &mut ChangeList,
    scope: String,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let old_path = required(&fields, "oldPath", "import-moved")?;
    let new_path = required(&fields, "newPath", "import-moved")?;
    let parsed = Scope::parse(&scope)?;
    match parsed.kind() {
        ScopeKind::Span { .. } => {
            changes.add(ImportMoved::recorded(
                parsed,
                Some(required_line(&fields, "new", "import-moved")?),
                old_path,
                new_path,
            ));
        }
        ScopeKind::Lines { .. } => {
            let new = if parsed.is_single() {
                Some(required_line(&fields, "new", "import-moved")?)
            } else {
                None
            };
            changes.add(ImportMoved::recorded(parsed, new, old_path, new_path));
        }
        ScopeKind::Global | ScopeKind::Directory => {
            changes.add(ImportMoved::directory(parsed, old_path, new_path));
        }
        _ => {
            return Err(format!(
                "import-moved scope must be a directory, lines, or a span, not {parsed}"
            ));
        }
    }
    Ok(())
}

fn parse_constant_changed(
    changes: &mut ChangeList,
    scope: String,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let span = one_line_or_span(&scope, "constant-changed")?;
    let old_value = required(&fields, "oldvalue", "constant-changed")?;
    let new_value = required(&fields, "newvalue", "constant-changed")?;
    if !constant_pair(span.path(), &old_value, &new_value) {
        if !constant_value(span.path(), &old_value) {
            return Err(format!("constant-changed has invalid oldvalue {old_value}"));
        }
        return Err(format!("constant-changed has invalid newvalue {new_value}"));
    }
    changes.add(ConstantChanged::new(
        span,
        required_line(&fields, "new", "constant-changed")?,
        old_value,
        new_value,
    ));
    Ok(())
}

fn parse_expression_changed(
    changes: &mut ChangeList,
    scope: String,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let span = one_line_or_span(&scope, "expression-changed")?;
    let old_text = required(&fields, "oldtext", "expression-changed")?;
    let new_text = required(&fields, "newtext", "expression-changed")?;
    if old_text.is_empty() {
        return Err("expression-changed is missing old text".to_string());
    }
    if old_text == new_text {
        return Err("expression-changed has the same text".to_string());
    }
    changes.add(ExpressionChanged::new(
        span,
        required_line(&fields, "new", "expression-changed")?,
        old_text,
        new_text,
    ));
    Ok(())
}

fn parse_string_modified(
    changes: &mut ChangeList,
    scope: String,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let (span, updated_line, original_text, updated_text) =
        parse_inside_text("string-modified", scope, fields)?;
    changes.add(StringModified::new(
        span,
        updated_line,
        original_text,
        updated_text,
    ));
    Ok(())
}

fn parse_comment_modified(
    changes: &mut ChangeList,
    scope: String,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let (span, updated_line, original_text, updated_text) =
        parse_inside_text("comment-modified", scope, fields)?;
    changes.add(CommentModified::new(
        span,
        updated_line,
        original_text,
        updated_text,
    ));
    Ok(())
}

/// The scope, line, and two texts of a string or comment modification.
///
/// The two texts are the change inside the line. They differ. One of them
/// may be empty when the edit inserts or deletes that text.
fn parse_inside_text(
    kind: &str,
    scope: String,
    fields: BTreeMap<String, String>,
) -> Result<(Scope, usize, String, String), String> {
    let span = one_line_or_span(&scope, kind)?;
    let original_text = required(&fields, "originaltext", kind)?;
    let updated_text = required(&fields, "updatedtext", kind)?;
    if original_text == updated_text {
        return Err(format!("{kind} has the same text"));
    }
    Ok((
        span,
        required_line(&fields, "new", kind)?,
        original_text,
        updated_text,
    ))
}

fn parse_whitespace_added(
    changes: &mut ChangeList,
    scope: String,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let span = one_line(&scope, "whitespace-added")?;
    let text = required(&fields, "text", "whitespace-added")?;
    if text.is_empty() || !only_ascii_blank(&text) {
        return Err(format!("whitespace-added has invalid text {text}"));
    }
    changes.add(WhitespaceAdded::new(
        span,
        required_line(&fields, "new", "whitespace-added")?,
        required_offset(&fields, "start", "whitespace-added")?,
        text,
    ));
    Ok(())
}

fn parse_whitespace_removed(
    changes: &mut ChangeList,
    scope: String,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    let span = one_line(&scope, "whitespace-removed")?;
    let count = required_offset(&fields, "count", "whitespace-removed")?;
    if count == 0 {
        return Err("whitespace-removed has invalid count 0".to_string());
    }
    changes.add(WhitespaceRemoved::new(
        span,
        required_line(&fields, "new", "whitespace-removed")?,
        required_offset(&fields, "start", "whitespace-removed")?,
        count,
    ));
    Ok(())
}

/// One old line, or a span on one old line.
///
/// A span is one line. A range of lines is rejected. Any other kind is rejected.
fn one_line_or_span(scope: &str, kind: &str) -> Result<Scope, String> {
    let parsed = Scope::parse(scope)?;
    match parsed.kind() {
        ScopeKind::Span { .. } => Ok(parsed),
        ScopeKind::Lines { .. } if parsed.is_single() => Ok(parsed),
        ScopeKind::Lines { .. } => Err(format!("{kind} covers one line, not {scope}")),
        _ => Err(format!(
            "{kind} scope must be a line or a span, not {parsed}"
        )),
    }
}

/// A line scope that names exactly one old line.
fn one_line(scope: &str, kind: &str) -> Result<Scope, String> {
    let span = Scope::parse(scope)?;
    if !matches!(span.kind(), ScopeKind::Lines { .. }) {
        return Err(format!("{kind} scope must be lines, not {span}"));
    }
    if !span.is_single() {
        return Err(format!("{kind} covers one line, not {scope}"));
    }
    Ok(span)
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
    scope: String,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    changes.add(DirectoryAdded {
        scope: Scope::parse(&scope)?,
        path: required(&fields, "path", "directory-added")?,
    });
    Ok(())
}

fn parse_directory_deleted(
    changes: &mut ChangeList,
    scope: String,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    changes.add(DirectoryDeleted {
        scope: Scope::parse(&scope)?,
        path: required(&fields, "path", "directory-deleted")?,
    });
    Ok(())
}

/// A `file-changed` change: the old and new hashes, or bytes that replace the file.
///
/// The file path is the change's scope. Hashes are `old` and `new`. A
/// replacement has `contents` instead. Both are the same change type.
fn file_changed(
    changes: &mut ChangeList,
    scope: String,
    fields: BTreeMap<String, String>,
) -> Result<(), String> {
    if fields.contains_key("contents") {
        changes.add(FileChanged::contents(
            Scope::file(&scope),
            stored_bytes(&fields, "file-changed")?,
        ));
        return Ok(());
    }
    changes.add(FileChanged::hashes(
        Scope::file(&scope),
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
fn required(fields: &BTreeMap<String, String>, key: &str, kind: &str) -> Result<String, String> {
    fields
        .get(key)
        .cloned()
        .ok_or_else(|| format!("{kind} is missing {key}"))
}

/// One key and its value from a semdif line.
fn field(text: &str) -> Result<(String, String), String> {
    let (key, value) = text
        .split_once(':')
        .ok_or_else(|| format!("invalid semdif line: {text}"))?;
    Ok((key.trim().to_string(), unquote(value.trim())?))
}

/// The text stored in a semdif value.
///
/// A quoted value can contain characters that would otherwise change the record.
fn unquote(value: &str) -> Result<String, String> {
    let Some(inner) = value.strip_prefix('"') else {
        return Ok(value.to_string());
    };
    let Some(inner) = inner.strip_suffix('"') else {
        return Err(format!("invalid quoted value: {value}"));
    };
    let mut decoded = String::new();
    let mut chars = inner.chars();
    while let Some(character) = chars.next() {
        if character == '\\' {
            match chars.next() {
                Some('\\') => decoded.push('\\'),
                Some('"') => decoded.push('"'),
                Some('n') => decoded.push('\n'),
                Some('r') => decoded.push('\r'),
                Some('t') => decoded.push('\t'),
                Some('u') => decoded.push(decode_hex_char(&mut chars, value)?),
                _ => return Err(format!("invalid quoted value: {value}")),
            }
        } else {
            decoded.push(character);
        }
    }
    Ok(decoded)
}

fn decode_hex_char(chars: &mut std::str::Chars<'_>, value: &str) -> Result<char, String> {
    let mut hex = String::new();
    for _ in 0..4 {
        let Some(digit) = chars.next() else {
            return Err(format!("invalid quoted value: {value}"));
        };
        hex.push(digit);
    }
    let code =
        u32::from_str_radix(&hex, 16).map_err(|_| format!("invalid quoted value: {value}"))?;
    char::from_u32(code).ok_or_else(|| format!("invalid quoted value: {value}"))
}

#[cfg(test)]
mod tests {
    use super::{header_document, parse_changes, parse_preamble, scope_for_named_block};
    use crate::change::{
        disambiguate_file, ChangeList, ConstantChanged, IdentifierRenamed, Scope, ScopeKind,
    };

    #[test]
    fn a_span_scope_round_trips_and_old_place_fields_are_ignored() {
        let document = "\
changes:
  - type: constant-changed
    scope: \"src/main.rs:1(15-16)\"
    details:
      new: 1
      oldvalue: \"1\"
      newvalue: \"3\"
  - type: constant-changed
    scope: \"src/main.rs:1(19-20)\"
    details:
      new: 1
      oldvalue: \"2\"
      newvalue: \"4\"
  - type: constant-changed
    scope: \"src/main.rs:2\"
    details:
      new: 2
      oldvalue: \"7\"
      newvalue: \"8\"
";
        let changes = parse_changes(document).expect("constants");
        assert_eq!(changes[0].scope().as_str(), "src/main.rs:1(15-16)");
        assert_eq!(changes[1].scope().as_str(), "src/main.rs:1(19-20)");
        assert_eq!(changes[2].scope().as_str(), "src/main.rs:2");
        assert!(matches!(
            changes[0].scope().kind(),
            ScopeKind::Span {
                line: 1,
                start: 15,
                end: 16,
                ..
            }
        ));
        assert_eq!(changes[0].scope().start(), 1);
        assert_eq!(changes[0].scope().end(), 1);
        assert!(matches!(changes[2].scope().kind(), ScopeKind::Lines { .. }));
        assert_eq!(changes[0].covered(), None);
        let mut details = String::new();
        changes[0].write_details(&mut details);
        assert!(!details.contains("occurrence"), "{details}");
        assert!(!details.contains("position"), "{details}");

        let with_old_fields = "\
changes:
  - type: constant-changed
    scope: \"src/main.rs:1\"
    details:
      new: 1
      oldvalue: \"1\"
      newvalue: \"3\"
      occurrence: 1
      position: 16
";
        let changes = parse_changes(with_old_fields).expect("old place fields");
        assert_eq!(changes[0].scope().as_str(), "src/main.rs:1");
        assert_eq!(changes[0].covered(), None);
        let mut details = String::new();
        changes[0].write_details(&mut details);
        assert!(!details.contains("occurrence"), "{details}");
        assert!(!details.contains("position"), "{details}");
    }

    #[test]
    fn repeated_constants_name_characters_from_where_they_start() {
        let line = Scope::line("src/main.rs", 1);
        let mut changes = ChangeList::new();
        changes.add(ConstantChanged::new(line.clone(), 1, "1".to_string(), "3".to_string()).at(16));
        changes.add(ConstantChanged::new(line.clone(), 1, "2".to_string(), "4".to_string()).at(20));
        changes.add(
            ConstantChanged::new(
                Scope::line("src/main.rs", 2),
                2,
                "7".to_string(),
                "8".to_string(),
            )
            .at(15),
        );
        let lines = vec![
            "    let café = 1 + 2;".to_string(),
            "    let only = 7;".to_string(),
        ];
        disambiguate_file(&mut changes, "src/main.rs", &lines);
        assert_eq!(changes[0].scope().as_str(), "src/main.rs:1(15-16)");
        assert_eq!(changes[1].scope().as_str(), "src/main.rs:1(19-20)");
        assert_eq!(changes[2].scope().as_str(), "src/main.rs:2");
    }

    #[test]
    fn a_one_line_rename_needs_no_position() {
        let document = "\
changes:
  - type: identifier-renamed
    scope: \"src/main.rs:1\"
    details:
      new: 1
      oldname: \"foo\"
      newname: \"bar\"
";
        let changes = parse_changes(document).expect("rename");
        assert_eq!(changes[0].covered(), None);
        let mut details = String::new();
        changes[0].write_details(&mut details);
        assert!(!details.contains("position"), "{details}");

        let with_position = "\
changes:
  - type: identifier-renamed
    scope: \"src/main.rs:1\"
    details:
      new: 1
      oldname: \"foo\"
      newname: \"bar\"
      position: 0
";
        let changes = parse_changes(with_position).expect("position is ignored");
        assert_eq!(changes[0].scope().as_str(), "src/main.rs:1");
        assert_eq!(changes[0].covered(), None);
        let mut details = String::new();
        changes[0].write_details(&mut details);
        assert!(!details.contains("position"), "{details}");

        let range = "\
changes:
  - type: identifier-renamed
    scope: \"src/main.rs:1-2\"
    details:
      oldname: \"foo\"
      newname: \"bar\"
";
        let changes = parse_changes(range).expect("a run of lines");
        assert_eq!(changes[0].covered(), None);

        let line = Scope::line("src/main.rs", 1);
        let mut changes = ChangeList::new();
        changes.add(IdentifierRenamed::new(
            line.clone(),
            1,
            "foo".to_string(),
            "bar".to_string(),
            0,
        ));
        changes.add(IdentifierRenamed::new(
            line,
            1,
            "foo".to_string(),
            "baz".to_string(),
            4,
        ));
        disambiguate_file(&mut changes, "src/main.rs", &["foo foo".to_string()]);
        assert_eq!(changes[0].scope().as_str(), "src/main.rs:1(0-3)");
        assert_eq!(changes[1].scope().as_str(), "src/main.rs:1(4-7)");
        assert_eq!(changes[0].covered(), Some((0, 3)));
        assert_eq!(changes[1].covered(), Some((4, 7)));
    }

    #[test]
    fn a_named_block_rejects_a_line_span() {
        assert!(matches!(
            scope_for_named_block("src/main.rs[Count]").unwrap().kind(),
            ScopeKind::Block { .. }
        ));
        assert_eq!(
            scope_for_named_block("src/main.rs").unwrap(),
            Scope::directory("src/main.rs")
        );
        let message = scope_for_named_block("src/main.rs:4").unwrap_err();
        assert!(message.contains("named block"), "{message}");
        let message = scope_for_named_block("src/main.rs:4(1-2)").unwrap_err();
        assert!(message.contains("named block"), "{message}");
    }

    #[test]
    fn a_rename_rejects_a_named_block_scope() {
        let document = "\
changes:
  - type: identifier-renamed
    scope: \"src/main.rs[Count]\"
    details:
      oldname: \"foo\"
      newname: \"bar\"
";
        let message = match parse_changes(document) {
            Err(message) => message,
            Ok(_) => panic!("a named-block scope was accepted"),
        };
        assert!(message.contains("directory, lines, or a span"), "{message}");
    }

    #[test]
    fn the_header_names_the_hash_and_both_encodings() {
        let header = header_document("0.1.0", "2020-01-01T00:00:00Z");
        assert_eq!(
            header,
            "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
"
        );
    }

    fn line_change(kind: &str, lines: &str, comment: &str, whitespace: &str) -> String {
        let mut flags = String::new();
        if !comment.is_empty() {
            flags.push_str(&format!("      isComment: {comment}\n"));
        }
        if !whitespace.is_empty() {
            flags.push_str(&format!("      isWhitespace: {whitespace}\n"));
        }
        format!(
            "\
changes:
  - type: {kind}
    scope: \"src/main.rs\"
    details:
      old: 1
      lines: {lines}
      new: 1
      text: \"// note\"
{flags}"
        )
    }

    fn assert_flags(document: &str, is_comment: bool, is_whitespace: bool) {
        let changes = parse_changes(document).expect("line change");
        assert_eq!(changes.len(), 1);
        let line = changes[0].line_edit().expect("line edit");
        assert_eq!(line.is_comment(), is_comment);
        assert_eq!(line.is_whitespace(), is_whitespace);
        let mut details = String::new();
        changes[0].write_details(&mut details);
        if is_comment {
            assert!(details.contains("isComment: true\n"), "{details}");
        } else {
            assert!(!details.contains("isComment"), "{details}");
        }
        if is_whitespace {
            assert!(details.contains("isWhitespace: true\n"), "{details}");
        } else {
            assert!(!details.contains("isWhitespace"), "{details}");
        }
    }

    #[test]
    fn a_comment_flag_round_trips_and_defaults_to_false() {
        for (kind, lines) in [
            ("line-added", "+1"),
            ("line-removed", "-1"),
            ("line-modified", "+0"),
        ] {
            assert_flags(&line_change(kind, lines, "true", ""), true, false);
            assert_flags(&line_change(kind, lines, "", ""), false, false);
            assert_flags(&line_change(kind, lines, "false", ""), false, false);
        }
    }

    #[test]
    fn rejects_an_invalid_comment_flag() {
        let message = match parse_changes(&line_change("line-added", "+1", "yes", "")) {
            Err(message) => message,
            Ok(_) => panic!("invalid isComment was accepted"),
        };
        assert!(message.contains("invalid isComment yes"), "{message}");
    }

    #[test]
    fn a_whitespace_flag_round_trips_and_defaults_to_false() {
        for (kind, lines) in [
            ("line-added", "+1"),
            ("line-removed", "-1"),
            ("line-modified", "+0"),
        ] {
            assert_flags(&line_change(kind, lines, "", "true"), false, true);
            assert_flags(&line_change(kind, lines, "", ""), false, false);
            assert_flags(&line_change(kind, lines, "", "false"), false, false);
        }
    }

    #[test]
    fn rejects_an_invalid_whitespace_flag() {
        let message = match parse_changes(&line_change("line-added", "+1", "", "yes")) {
            Err(message) => message,
            Ok(_) => panic!("invalid isWhitespace was accepted"),
        };
        assert!(message.contains("invalid isWhitespace yes"), "{message}");
    }

    #[test]
    fn a_line_can_be_a_comment_and_whitespace() {
        assert_flags(
            &line_change("line-modified", "+0", "true", "true"),
            true,
            true,
        );
    }

    #[test]
    fn a_constant_change_records_the_digits() {
        let document = "\
changes:
  - type: constant-changed
    scope: \"src/main.rs:2\"
    details:
      new: 2
      oldvalue: \"1\"
      newvalue: \"42\"
";
        let changes = parse_changes(document).expect("constant");
        assert_eq!(changes[0].kind(), "constant-changed");
        assert_eq!(changes[0].covered(), None);
        let mut details = String::new();
        changes[0].write_details(&mut details);
        assert!(details.contains("oldvalue: \"1\"\n"), "{details}");
        assert!(details.contains("newvalue: \"42\"\n"), "{details}");
        assert!(!details.contains("occurrence"), "{details}");
        assert!(!details.contains("position"), "{details}");

        let invalid = "\
changes:
  - type: constant-changed
    scope: \"src/main.rs:2\"
    details:
      new: 2
      oldvalue: \"1a\"
      newvalue: \"42\"
";
        let message = match parse_changes(invalid) {
            Err(message) => message,
            Ok(_) => panic!("invalid oldvalue was accepted"),
        };
        assert!(message.contains("invalid oldvalue 1a"), "{message}");

        let negative = "\
changes:
  - type: constant-changed
    scope: \"src/main.rs:2\"
    details:
      new: 2
      oldvalue: \"-1\"
      newvalue: \"-2\"
";
        let changes = parse_changes(negative).expect("negative integer");
        let mut details = String::new();
        changes[0].write_details(&mut details);
        assert!(details.contains("oldvalue: \"-1\"\n"), "{details}");

        let operator = "\
changes:
  - type: constant-changed
    scope: \"src/main.rs:2\"
    details:
      new: 2
      oldvalue: \"--1\"
      newvalue: \"2\"
";
        let message = match parse_changes(operator) {
            Err(message) => message,
            Ok(_) => panic!("--1 was accepted"),
        };
        assert!(message.contains("invalid oldvalue --1"), "{message}");

        let boolean = "\
changes:
  - type: constant-changed
    scope: \"src/main.rs:2\"
    details:
      new: 2
      oldvalue: \"true\"
      newvalue: \"false\"
";
        let changes = parse_changes(boolean).expect("boolean");
        let mut details = String::new();
        changes[0].write_details(&mut details);
        assert!(details.contains("oldvalue: \"true\"\n"), "{details}");
        assert!(details.contains("newvalue: \"false\"\n"), "{details}");

        let python = "\
changes:
  - type: constant-changed
    scope: \"calc.py:1\"
    details:
      new: 1
      oldvalue: \"True\"
      newvalue: \"False\"
";
        parse_changes(python).expect("python boolean");

        let c_name = "\
changes:
  - type: constant-changed
    scope: \"src/main.c:2\"
    details:
      new: 2
      oldvalue: \"true\"
      newvalue: \"false\"
";
        let message = match parse_changes(c_name) {
            Err(message) => message,
            Ok(_) => panic!("a C boolean was accepted"),
        };
        assert!(message.contains("invalid oldvalue true"), "{message}");

        let rust_python = "\
changes:
  - type: constant-changed
    scope: \"src/main.rs:2\"
    details:
      new: 2
      oldvalue: \"True\"
      newvalue: \"False\"
";
        let message = match parse_changes(rust_python) {
            Err(message) => message,
            Ok(_) => panic!("True was accepted for Rust"),
        };
        assert!(message.contains("invalid oldvalue True"), "{message}");
    }

    #[test]
    fn an_expression_change_records_its_text() {
        let document = "\
changes:
  - type: expression-changed
    scope: \"src/main.rs:4\"
    details:
      new: 4
      oldtext: \"return None;\"
      newtext: \"return Ok(None);\"
";
        let changes = parse_changes(document).expect("expression");
        assert_eq!(changes[0].kind(), "expression-changed");
        assert_eq!(changes[0].covered(), None);
        let mut details = String::new();
        changes[0].write_details(&mut details);
        assert!(details.contains("oldtext: \"return None;\"\n"), "{details}");
        assert!(
            details.contains("newtext: \"return Ok(None);\"\n"),
            "{details}"
        );
        assert!(!details.contains("occurrence"), "{details}");
        assert!(!details.contains("position"), "{details}");

        let with_position = "\
changes:
  - type: expression-changed
    scope: \"src/main.rs:4\"
    details:
      new: 4
      oldtext: \"None\"
      newtext: \"Ok(None)\"
      occurrence: 1
      position: 11
";
        let changes = parse_changes(with_position).expect("old place fields");
        assert_eq!(changes[0].scope().as_str(), "src/main.rs:4");
        assert_eq!(changes[0].covered(), None);
        let mut details = String::new();
        changes[0].write_details(&mut details);
        assert!(!details.contains("occurrence"), "{details}");
        assert!(!details.contains("position"), "{details}");

        let range = "\
changes:
  - type: expression-changed
    scope: \"src/main.rs:1-2\"
    details:
      new: 1
      oldtext: \"None\"
      newtext: \"Ok(None)\"
";
        let message = match parse_changes(range) {
            Err(message) => message,
            Ok(_) => panic!("a line range was accepted"),
        };
        assert!(message.contains("covers one line"), "{message}");

        let directory = "\
changes:
  - type: expression-changed
    scope: \"src\"
    details:
      new: 1
      oldtext: \"None\"
      newtext: \"Ok(None)\"
";
        let message = match parse_changes(directory) {
            Err(message) => message,
            Ok(_) => panic!("a directory scope was accepted"),
        };
        assert!(
            message.contains("scope must be a line or a span"),
            "{message}"
        );

        let empty = "\
changes:
  - type: expression-changed
    scope: \"src/main.rs:1\"
    details:
      new: 1
      oldtext: \"\"
      newtext: \"Ok(\"
";
        let message = match parse_changes(empty) {
            Err(message) => message,
            Ok(_) => panic!("empty old text was accepted"),
        };
        assert!(message.contains("missing old text"), "{message}");
    }

    #[test]
    fn a_whitespace_span_records_where_it_starts() {
        let added = "\
changes:
  - type: whitespace-added
    scope: \"src/main.rs:2\"
    details:
      new: 4
      start: 0
      text: \"    \"
";
        let changes = parse_changes(added).expect("added");
        assert_eq!(changes[0].kind(), "whitespace-added");
        assert_eq!(changes[0].scope(), "src/main.rs:2");
        let mut details = String::new();
        changes[0].write_details(&mut details);
        assert!(details.contains("new: 4\n"), "{details}");
        assert!(details.contains("start: 0\n"), "{details}");
        assert!(details.contains("text: \"    \"\n"), "{details}");

        let removed = "\
changes:
  - type: whitespace-removed
    scope: \"src/main.rs:3\"
    details:
      new: 3
      start: 4
      count: 2
";
        let changes = parse_changes(removed).expect("removed");
        assert_eq!(changes[0].kind(), "whitespace-removed");
        let mut details = String::new();
        changes[0].write_details(&mut details);
        assert!(details.contains("start: 4\n"), "{details}");
        assert!(details.contains("count: 2\n"), "{details}");

        let tab = "\
changes:
  - type: whitespace-added
    scope: \"src/main.rs:1\"
    details:
      new: 1
      start: 3
      text: \"\\t\"
";
        let changes = parse_changes(tab).expect("tab");
        let mut details = String::new();
        changes[0].write_details(&mut details);
        assert!(details.contains("text: \"\\t\"\n"), "{details}");

        let code = "\
changes:
  - type: whitespace-added
    scope: \"src/main.rs:1\"
    details:
      new: 1
      start: 0
      text: \"let\"
";
        let message = match parse_changes(code) {
            Err(message) => message,
            Ok(_) => panic!("code was accepted as whitespace"),
        };
        assert!(message.contains("invalid text let"), "{message}");

        let blank = "\
changes:
  - type: whitespace-added
    scope: \"src/main.rs:1\"
    details:
      new: 1
      start: 0
      text: \"\"
";
        let message = match parse_changes(blank) {
            Err(message) => message,
            Ok(_) => panic!("empty whitespace was accepted"),
        };
        assert!(message.contains("invalid text"), "{message}");

        let empty = "\
changes:
  - type: whitespace-removed
    scope: \"src/main.rs:1\"
    details:
      new: 1
      start: 0
      count: 0
";
        let message = match parse_changes(empty) {
            Err(message) => message,
            Ok(_) => panic!("a count of zero was accepted"),
        };
        assert!(message.contains("invalid count 0"), "{message}");

        let range = "\
changes:
  - type: whitespace-added
    scope: \"src/main.rs:1-2\"
    details:
      new: 1
      start: 0
      text: \" \"
";
        let message = match parse_changes(range) {
            Err(message) => message,
            Ok(_) => panic!("a line range was accepted"),
        };
        assert!(message.contains("covers one line"), "{message}");

        let file = "\
changes:
  - type: whitespace-removed
    scope: \"src/main.rs\"
    details:
      new: 1
      start: 0
      count: 1
";
        let message = match parse_changes(file) {
            Err(message) => message,
            Ok(_) => panic!("a file scope was accepted"),
        };
        assert!(message.contains("scope must be lines"), "{message}");
    }

    #[test]
    fn a_named_block_records_its_category_and_name() {
        let document = "\
changes:
  - type: named-block-added
    scope: \"src/main.rs\"
    details:
      old: 1
      lines: +1
      new: 1
      text: \"fn fib() {}\"
      category: \"function\"
      name: \"fib\"
";
        let changes = parse_changes(document).expect("named block");
        let mut details = String::new();
        changes[0].write_details(&mut details);
        assert!(details.contains("category: \"function\"\n"), "{details}");
        assert!(details.contains("name: \"fib\"\n"), "{details}");

        let missing_category = "\
changes:
  - type: named-block-added
    scope: \"src/main.rs\"
    details:
      old: 1
      lines: +1
      new: 1
      text: \"fn fib() {}\"
      name: \"fib\"
";
        let message = match parse_changes(missing_category) {
            Err(message) => message,
            Ok(_) => panic!("missing category was accepted"),
        };
        assert!(message.contains("missing category"), "{message}");

        let unknown = "\
changes:
  - type: named-block-added
    scope: \"src/main.rs\"
    details:
      old: 1
      lines: +1
      new: 1
      text: \"fn fib() {}\"
      category: \"widget\"
      name: \"fib\"
";
        let message = match parse_changes(unknown) {
            Err(message) => message,
            Ok(_) => panic!("unknown category was accepted"),
        };
        assert!(message.contains("invalid category widget"), "{message}");

        let missing_name = "\
changes:
  - type: named-block-added
    scope: \"src/main.rs\"
    details:
      old: 1
      lines: +1
      new: 1
      text: \"fn fib() {}\"
      category: \"function\"
";
        let message = match parse_changes(missing_name) {
            Err(message) => message,
            Ok(_) => panic!("missing name was accepted"),
        };
        assert!(message.contains("missing name"), "{message}");
    }

    #[test]
    fn a_named_block_removal_records_its_category_and_name() {
        let document = "\
changes:
  - type: named-block-removed
    scope: \"src/main.rs[Count]\"
    details:
      old: 2
      lines: -1
      new: 2
      text: \"    fn step(&self) {}\"
      category: \"method\"
      name: \"step\"
";
        let changes = parse_changes(document).expect("named block");
        assert_eq!(changes[0].kind(), "named-block-removed");
        assert_eq!(changes[0].scope(), "src/main.rs[Count]");
        assert_eq!(changes[0].content().expect("content").file(), "src/main.rs");
        let mut details = String::new();
        changes[0].write_details(&mut details);
        assert!(details.contains("lines: -1\n"), "{details}");
        assert!(details.contains("category: \"method\"\n"), "{details}");
        assert!(details.contains("name: \"step\"\n"), "{details}");

        let positive = "\
changes:
  - type: named-block-removed
    scope: \"src/main.rs\"
    details:
      old: 1
      lines: +1
      new: 1
      text: \"fn fib() {}\"
      category: \"function\"
      name: \"fib\"
";
        let message = match parse_changes(positive) {
            Err(message) => message,
            Ok(_) => panic!("a positive line count was accepted"),
        };
        assert!(
            message.contains("named-block-removed has invalid lines +1"),
            "{message}"
        );
    }

    #[test]
    fn a_file_addition_can_be_scoped_to_its_directory() {
        let document = "\
changes:
  - type: file-added
    scope: \"src\"
    details:
      path: \"src/new.txt\"
      hash: \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"
      contents: \"hi\"
";
        let changes = parse_changes(document).expect("file added");
        assert_eq!(changes[0].scope(), &Scope::directory("src"));

        let whole_tree = "\
changes:
  - type: file-added
    scope: \".\"
    details:
      path: \"new.txt\"
      hash: \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"
      contents: \"hi\"
";
        let changes = parse_changes(whole_tree).expect("file added");
        assert_eq!(changes[0].scope(), &Scope::global());
    }

    fn preamble_error(document: &str) -> String {
        match parse_preamble(document) {
            Err(message) => message,
            Ok(_) => panic!("the semdif was accepted"),
        }
    }

    fn opening(summary: &str, after: &str) -> String {
        format!(
            "\
header:
  timestamp: \"2020-01-01T00:00:00Z\"
  binary-encoding: \"base64\"
  semdiff: \"0.1.0\"
  extra: \"ignored\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
{summary}{after}"
        )
    }

    #[test]
    fn the_preamble_reads_the_header_and_the_summary() {
        let document = opening(
            "\
summary:
  lines-removed: 1
  files: 1
  changes: 2
  lines-added: 3
",
            "\
changes:
  - type: file-added
    scope: \".\"
    details:
      path: \"note.txt\"
",
        );
        let preamble = parse_preamble(&document).expect("preamble");
        assert_eq!(preamble.header.semdiff, "0.1.0");
        assert_eq!(preamble.header.timestamp, "2020-01-01T00:00:00Z");
        assert_eq!(preamble.header.hash, "sha256");
        assert_eq!(preamble.header.text_encoding, "utf-8");
        assert_eq!(preamble.header.binary_encoding, "base64");
        let summary = preamble.summary.expect("summary");
        assert_eq!(summary.changes, 2);
        assert_eq!(summary.files, 1);
        assert_eq!(summary.lines_added, 3);
        assert_eq!(summary.lines_removed, 1);
    }

    #[test]
    fn a_header_without_a_summary_is_a_preamble() {
        let preamble = parse_preamble(&opening("", "")).expect("header only");
        assert!(preamble.summary.is_none());

        let with_changes =
            parse_preamble(&opening("", "changes:\n  - type: file-added\n")).expect("changes");
        assert!(with_changes.summary.is_none());
    }

    #[test]
    fn a_semdif_without_a_header_is_rejected() {
        let message = preamble_error("");
        assert_eq!(message, "semdif is missing a header");

        let message = preamble_error("  semdiff: \"0.1.0\"\n");
        assert_eq!(message, "unexpected field in semdif: semdiff: \"0.1.0\"");

        let message = preamble_error("summary:\n  changes: 1\n");
        assert_eq!(message, "unexpected section in semdif: summary:");
    }

    #[test]
    fn a_header_field_must_be_present_and_unique() {
        let missing = "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
";
        let message = preamble_error(missing);
        assert_eq!(message, "header is missing binary-encoding");

        let duplicate = "\
header:
  semdiff: \"0.1.0\"
  semdiff: \"0.2.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
";
        let message = preamble_error(duplicate);
        assert_eq!(message, "header has duplicate semdiff");
    }

    #[test]
    fn a_summary_count_must_be_a_non_negative_integer() {
        let document = opening(
            "\
summary:
  changes: +1
  files: 1
  lines-added: 0
  lines-removed: 0
",
            "",
        );
        let message = preamble_error(&document);
        assert_eq!(message, "summary has invalid changes +1");

        let missing = opening(
            "\
summary:
  files: 1
  lines-added: 0
  lines-removed: 0
",
            "",
        );
        let message = preamble_error(&missing);
        assert_eq!(message, "summary is missing changes");

        let huge = opening(
            "\
summary:
  changes: 999999999999999999999
  files: 1
  lines-added: 0
  lines-removed: 0
",
            "",
        );
        let message = preamble_error(&huge);
        assert_eq!(message, "summary has invalid changes 999999999999999999999");
    }

    #[test]
    fn a_section_after_the_summary_must_be_the_changes() {
        let document = opening(
            "\
summary:
  changes: 1
  files: 1
  lines-added: 0
  lines-removed: 0
notes:
  changes: 1
",
            "",
        );
        let message = preamble_error(&document);
        assert_eq!(message, "unexpected section in semdif: notes:");
    }
}
