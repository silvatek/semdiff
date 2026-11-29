//! The shared shape of every change record, including how apply rebuilds a file
//! from one.
//!
//! Each kind of change is its own type and implements [`Change`]. That trait is
//! what every kind has: its semdif type, how widely it applies, the details it
//! writes, and how it is replayed on its own. [`ChangeList`] holds the
//! changes from one comparison. A kind that also edits lines, replaces a file,
//! or removes a directory implements that narrower trait and reveals it from
//! [`Change`].
//!
//! Directory changes, file changes, line changes, and span changes live in
//! their own modules. The list that holds them does too. Every change names
//! its scope with [`Scope`]. A span is a portion of one line. Its scope is
//! `path:line` or `path:start-end`. A rename or an import move that covers
//! several files names the directory instead.

mod changelist;
mod directory;
mod file;
mod line;
mod span;

pub(crate) use changelist::ChangeList;
pub(crate) use directory::{DirectoryAdded, DirectoryDeleted};
pub(crate) use file::{FileAdded, FileChanged, FileDeleted, FileMoved, FileRenamed};
pub(crate) use line::{
    merge_adjacent, promote_named_blocks, whitespace_match_adjustment, LineAdded, LineModified,
    LineRemoved, NamedBlockAdded, NamedBlockRemoved,
};
pub(crate) use span::{
    merge_identifier_files, merge_identifier_spans, merge_import_files, merge_import_spans,
    ConstantChanged, IdentifierRenamed, ImportMoved, SourceText,
};

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::filesystem::FileSystem;
use crate::Strings;

/// How widely a change applies.
///
/// `scope_str` is the text a semdif writes as `scope`. Every kind of scope
/// stores that text here, so a semdif and a sort can borrow it without asking
/// which kind this is. [`ScopeKind`] holds what differs. The whole tree is
/// written `.`. A directory is its path. A file is its path. A change inside
/// a named block is written `path[Name]`. A span is one old line, written
/// `path:line`, or a run of old lines, written `path:start-end`.
/// [`Scope::parent`] widens a scope. [`Scope::at_block`] and [`Scope::at_lines`]
/// tighten a file. Another kind is returned as that same scope, whose
/// [`ScopeKind`] says why it cannot be tightened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    scope_str: String,
    kind: ScopeKind,
}

/// What distinguishes one scope from another.
///
/// The semdif text lives on [`Scope`]. A directory and a file use that text
/// as their path. A named block and a line span also name the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ScopeKind {
    /// The whole tree. The scope text is `.`.
    Global,
    /// A directory that holds the files a change covers.
    Directory,
    /// One file.
    File,
    /// A change inside a named block. `name` is that block.
    Block { file: String, name: String },
    /// Old lines of one file. `start` and `end` are 1-based lines in the old file.
    Lines {
        file: String,
        start: usize,
        end: usize,
    },
}

impl Scope {
    /// The whole tree, written `.`.
    pub(crate) fn global() -> Self {
        Scope {
            scope_str: ".".to_string(),
            kind: ScopeKind::Global,
        }
    }

    /// A directory scope.
    ///
    /// `.` is [`ScopeKind::Global`], the whole tree.
    pub(crate) fn directory(path: &str) -> Self {
        if path == "." {
            Self::global()
        } else {
            Scope {
                scope_str: path.to_string(),
                kind: ScopeKind::Directory,
            }
        }
    }

    /// A change that applies to one file.
    pub(crate) fn file(path: &str) -> Self {
        Scope {
            scope_str: path.to_string(),
            kind: ScopeKind::File,
        }
    }

    /// A change inside a named block, written `path[Name]`.
    ///
    /// `name` is that block.
    pub(crate) fn block(file: &str, name: &str) -> Self {
        Scope {
            scope_str: format!("{file}[{name}]"),
            kind: ScopeKind::Block {
                file: file.to_string(),
                name: name.to_string(),
            },
        }
    }

    /// A span on the old `line` of `path`.
    pub(crate) fn line(path: &str, line: usize) -> Self {
        Self::lines(path, line, line)
    }

    /// A span on the old lines `start` through `end` of `path`.
    ///
    /// One line is written `path:line`. A run is written `path:start-end`.
    pub(crate) fn lines(path: &str, start: usize, end: usize) -> Self {
        let scope_str = if start == end {
            format!("{path}:{start}")
        } else {
            format!("{path}:{start}-{end}")
        };
        Scope {
            scope_str,
            kind: ScopeKind::Lines {
                file: path.to_string(),
                start,
                end,
            },
        }
    }

    /// The text written as `scope` in a semdif.
    pub(crate) fn as_str(&self) -> &str {
        &self.scope_str
    }

    /// What distinguishes this scope from the others.
    pub(crate) fn kind(&self) -> &ScopeKind {
        &self.kind
    }

    /// The path this scope names.
    ///
    /// A file, a named block, and a line span name the file. A directory names
    /// itself. [`ScopeKind::Global`] is `.`.
    pub(crate) fn path(&self) -> &str {
        match &self.kind {
            ScopeKind::Block { file, .. } | ScopeKind::Lines { file, .. } => file,
            ScopeKind::Global | ScopeKind::Directory | ScopeKind::File => &self.scope_str,
        }
    }

    /// The directory this scope covers, when it is not limited to one file.
    ///
    /// [`ScopeKind::Global`] covers the whole tree and is written `.`.
    pub(crate) fn directory_path(&self) -> Option<&str> {
        match &self.kind {
            ScopeKind::Global | ScopeKind::Directory => Some(&self.scope_str),
            _ => None,
        }
    }

    /// The first old line, when this scope names lines.
    ///
    /// A scope with no lines reports 0. A directory-scoped rename uses that
    /// same position.
    pub(crate) fn start(&self) -> usize {
        match &self.kind {
            ScopeKind::Lines { start, .. } => *start,
            _ => 0,
        }
    }

    /// The last old line, when this scope names lines.
    ///
    /// A scope with no lines reports 0. A single line has the same start and end.
    pub(crate) fn end(&self) -> usize {
        match &self.kind {
            ScopeKind::Lines { end, .. } => *end,
            _ => 0,
        }
    }

    /// Whether this scope names exactly one old line.
    pub(crate) fn is_single(&self) -> bool {
        match &self.kind {
            ScopeKind::Lines { start, end, .. } => start == end,
            _ => false,
        }
    }

    /// This file tightened to the named block `name`, written `path[Name]`.
    ///
    /// Any other kind is returned unchanged. Its [`ScopeKind`] is the reason.
    /// A line span widens with [`Scope::parent`] before it can name a block.
    pub(crate) fn at_block(&self, name: &str) -> Result<Scope, &Scope> {
        match &self.kind {
            ScopeKind::File => Ok(Scope::block(self.path(), name)),
            _ => Err(self),
        }
    }

    /// This file tightened to the old lines `start` through `end`.
    ///
    /// One line is written `path:line`. A run is written `path:start-end`.
    /// Any other kind is returned unchanged. Its [`ScopeKind`] is the reason.
    ///
    /// The diff still builds the first line scope from a path, so a caller
    /// that already holds a file scope is what tightens through this.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn at_lines(&self, start: usize, end: usize) -> Result<Scope, &Scope> {
        match &self.kind {
            ScopeKind::File => Ok(Scope::lines(self.path(), start, end)),
            _ => Err(self),
        }
    }

    /// The compare error when this scope cannot be tightened.
    ///
    /// The message names the scope text and its [`ScopeKind`].
    pub(crate) fn tighten_error(&self) -> String {
        let kind = match &self.kind {
            ScopeKind::Global => "global scope",
            ScopeKind::Directory => "directory",
            ScopeKind::File => "file",
            ScopeKind::Block { .. } => "named block",
            ScopeKind::Lines { .. } => "line span",
        };
        format!("scope {self} is a {kind}")
    }

    /// The next wider scope.
    ///
    /// A named block and a line span widen to their file. A file widens to
    /// the directory that contains it, and a directory widens to its parent.
    /// A file or directory at the top of the tree widens to the whole tree.
    /// The whole tree stays as it is.
    ///
    /// The diff still builds the first scope from a path, so a caller that
    /// already holds a scope is what widens through this.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn parent(&self) -> Scope {
        match &self.kind {
            ScopeKind::Global => Scope::global(),
            ScopeKind::Directory | ScopeKind::File => containing_directory(&self.scope_str),
            ScopeKind::Block { file, .. } | ScopeKind::Lines { file, .. } => Scope::file(file),
        }
    }
}

/// The directory that contains `path`, or the whole tree when `path` is at the top.
#[cfg_attr(not(test), allow(dead_code))]
fn containing_directory(path: &str) -> Scope {
    match path.rsplit_once('/') {
        Some((directory, name)) if !directory.is_empty() && !name.is_empty() => {
            Scope::directory(directory)
        }
        _ => Scope::global(),
    }
}

impl std::fmt::Display for Scope {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl PartialEq<str> for Scope {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

/// The file and old lines named by a span scope.
///
/// The scope is `path:line` or `path:start-end`. The lines are 1-based lines
/// in the old file, and the end is not before the start. The last `:` separates
/// the path from the lines, so a colon in the path stays in the path.
pub(crate) fn parse_span_scope(scope: &str) -> Result<Scope, String> {
    let Some((path, lines)) = scope.rsplit_once(':') else {
        return Err(span_scope_error(scope));
    };
    if path.is_empty() {
        return Err(span_scope_error(scope));
    }
    let (start, end) = parse_line_span(lines).ok_or_else(|| span_scope_error(scope))?;
    Ok(Scope::lines(path, start, end))
}

/// Reads an identifier-rename or import-moved scope.
///
/// `path:line` and `path:start-end` are line spans. A scope with no line
/// numbers is the directory those files share. `.` is [`ScopeKind::Global`], the
/// whole tree. A line number that is not a real line is an error.
pub(crate) fn parse_rename_scope(scope: &str) -> Result<Scope, String> {
    if scope.is_empty() {
        return Err(span_scope_error(scope));
    }
    if let Some((_, lines)) = scope.rsplit_once(':') {
        if is_line_shaped(lines) {
            return parse_span_scope(scope);
        }
    }
    Ok(Scope::directory(scope))
}

/// A file scope, or a named block written `path[Name]`.
///
/// The name in brackets is the block. Any other text is the file path, kept
/// as it was written.
pub(crate) fn parse_file_scope(scope: &str) -> Result<Scope, String> {
    if scope.is_empty() {
        return Err("scope is empty".to_string());
    }
    if let Some(parsed) = parse_block_scope(scope) {
        return Ok(parsed);
    }
    Ok(Scope::file(scope))
}

/// Reads a scope written on a file or directory change.
///
/// [`ScopeKind::Global`] is the usual scope, written `.`. A path with no line numbers is
/// a directory, so the change can be limited to the directory that contains
/// its path. A line span is `path:line` or `path:start-end`. A named block is
/// `path[Name]`.
pub(crate) fn parse_scope(scope: &str) -> Result<Scope, String> {
    if scope.is_empty() {
        return Err("scope is empty".to_string());
    }
    if let Some((_, lines)) = scope.rsplit_once(':') {
        if is_line_shaped(lines) {
            return parse_span_scope(scope);
        }
    }
    if let Some(parsed) = parse_block_scope(scope) {
        return Ok(parsed);
    }
    Ok(Scope::directory(scope))
}

fn parse_block_scope(scope: &str) -> Option<Scope> {
    let open = scope.rfind('[')?;
    let inside = scope[open + 1..].strip_suffix(']')?;
    if open == 0 || inside.is_empty() || inside.contains('[') {
        return None;
    }
    Some(Scope::block(&scope[..open], inside))
}

fn parse_line_span(lines: &str) -> Option<(usize, usize)> {
    let (start, end) = if let Some((start, end)) = lines.split_once('-') {
        (line_number(start)?, line_number(end)?)
    } else {
        let line = line_number(lines)?;
        (line, line)
    };
    if end < start {
        return None;
    }
    Some((start, end))
}

fn line_number(text: &str) -> Option<usize> {
    match text.parse::<usize>() {
        Ok(number) if number >= 1 => Some(number),
        _ => None,
    }
}

fn is_line_shaped(lines: &str) -> bool {
    let mut parts = lines.split('-');
    let Some(start) = parts.next() else {
        return false;
    };
    if !is_digits(start) {
        return false;
    }
    match parts.next() {
        None => true,
        Some(end) => parts.next().is_none() && is_digits(end),
    }
}

fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|character| character.is_ascii_digit())
}

fn span_scope_error(scope: &str) -> String {
    format!("span scope must be path:line or path:start-end, not {scope}")
}

/// What every change has.
///
/// A list of changes holds `Box<dyn Change>`, so a rename, a line edit, and a
/// directory deletion can sit together. A kind reveals the narrower traits it
/// implements. The defaults say that this kind does not.
pub(crate) trait Change {
    /// The semdif type name, such as `line-removed`.
    fn kind(&self) -> &'static str;

    /// How widely this change applies.
    ///
    /// A change to one file returns that file. A change that covers several
    /// files returns the directory that limits where it is applied. A change
    /// of the tree itself returns [`ScopeKind::Global`] unless a narrower scope was stored.
    fn scope(&self) -> &Scope;

    /// The pair used to order changes before they are written.
    ///
    /// A content edit is ordered by its file. A tree change overrides this
    /// when it is ordered by a path in its details.
    fn sort_key(&self) -> (&str, &str) {
        (self.scope().as_str(), "")
    }

    /// Writes the detail lines, under a `details` key the driver already opened.
    fn write_details(&self, document: &mut String);

    /// Replays this change on its own.
    ///
    /// A content edit is replayed with the other edits of its file, so its
    /// implementation reports that instead of changing anything.
    fn apply(&self, fs: &dyn FileSystem, source: &Path) -> Result<(), String>;

    /// Confirms a recorded hash before [`Change::apply`].
    ///
    /// An added, deleted, or renamed file records the SHA-256 of its bytes.
    /// A mismatch is an error, so apply leaves the tree unchanged. A change
    /// with no hash succeeds. `--ignore-hash` skips this check and applies
    /// the change anyway.
    fn check_recorded_hash(&self, _fs: &dyn FileSystem, _source: &Path) -> Result<(), String> {
        Ok(())
    }

    /// This change edits lines of its file, when it does.
    fn line_edit(&self) -> Option<&dyn LineEdit> {
        None
    }

    /// The mutable line edit, when merging needs to append to it.
    fn line_edit_mut(&mut self) -> Option<&mut dyn LineEdit> {
        None
    }

    /// This change is applied with the other edits of its file, when it is.
    fn content(&self) -> Option<&dyn Content> {
        None
    }

    /// The old and new hashes of a changed file, when this change carries them.
    fn digest(&self) -> Option<&dyn Digest> {
        None
    }

    /// The bytes that replace a whole file, when this change carries them.
    fn replacement(&self) -> Option<&dyn Replacement> {
        None
    }

    /// The directory this change removes, when it removes one.
    fn removed_directory(&self) -> Option<&dyn RemovedDirectory> {
        None
    }

    /// The file this change adds, when adding that file must wait for a
    /// directory at the same path to be removed.
    fn added_file(&self) -> Option<&dyn AddedFile> {
        None
    }

    /// This change moves a file, when it does.
    ///
    /// The content comparison reads the old bytes at [`FileMoved::from`] and
    /// records the edit at [`FileMoved::to`].
    fn file_move(&self) -> Option<&FileMoved> {
        None
    }

    /// This change renames an identifier, when it does.
    fn identifier_rename(&self) -> Option<IdentifierRename<'_>> {
        None
    }

    /// This change moves an import, when it does.
    fn import_move(&self) -> Option<ImportMove<'_>> {
        None
    }

    /// This change edits `path` when its file batch is applied.
    ///
    /// A content change edits the file it names. A directory-scoped rename
    /// edits every file under that directory.
    fn edits_file(&self, path: &str) -> bool {
        self.content().is_some_and(|item| item.file() == path)
    }

    /// The directory a span rename covers, when the scope names no lines.
    fn directory_scope(&self) -> Option<&str> {
        None
    }

    /// The file this change counts in the summary, when it names one file.
    ///
    /// A content edit names its file. An added or deleted file names its path.
    /// A rename or a move names the path the file has afterwards. A directory
    /// change and a directory-scoped rename name no file.
    fn changed_file(&self) -> Option<&str> {
        self.content()
            .map(|item| item.file())
            .filter(|file| !file.is_empty())
    }

    /// Lines this change adds.
    ///
    /// A line addition and a named-block addition add the line count already
    /// stored on the record. Every other kind adds none.
    fn lines_added(&self) -> usize {
        0
    }

    /// Lines this change removes.
    ///
    /// A line removal and a named-block removal remove the line count already
    /// stored on the record. Every other kind removes none.
    fn lines_removed(&self) -> usize {
        0
    }
}

/// The names and old lines of one identifier rename.
///
/// `file` is the file the rename already covers. `start` and `end` are the old
/// lines in that file. A rename of one line has the same start and end.
pub(crate) struct IdentifierRename<'a> {
    pub(crate) file: &'a str,
    pub(crate) oldname: &'a str,
    pub(crate) newname: &'a str,
    pub(crate) start: usize,
    pub(crate) end: usize,
}

/// The names and old lines of one import move.
///
/// The fields match an identifier rename so the two kinds merge the same way.
/// `file` is the file the move already covers. `start` and `end` are the old
/// lines in that file. A move of one line has the same start and end.
pub(crate) struct ImportMove<'a> {
    pub(crate) file: &'a str,
    pub(crate) oldname: &'a str,
    pub(crate) newname: &'a str,
    pub(crate) start: usize,
    pub(crate) end: usize,
}

/// A change applied with the other edits of one file.
///
/// Apply groups these by [`Content::file`], checks the old hash, builds the
/// new bytes, checks the new hash, and writes the file once. For a line
/// change, that file is the change's scope. For a span change, the scope is
/// `path:line` or `path:start-end` and the file is the path. A rename whose
/// scope is a directory joins the batch of each file it covers.
pub(crate) trait Content {
    /// The file those edits share.
    fn file(&self) -> &str;
}

/// The old and new SHA-256 hex hashes of one changed file.
pub(crate) trait Digest {
    fn old_hash(&self) -> &str;
    fn new_hash(&self) -> &str;
}

/// Bytes that replace a whole file.
pub(crate) trait Replacement {
    fn bytes(&self) -> &[u8];
}

/// An edit of one or more lines.
///
/// `extend` stays separate unless this kind joins an adjacent run of the same
/// kind. A span change does not.
pub(crate) trait LineEdit {
    /// `old`, then `new`.
    fn position(&self) -> (usize, usize);

    /// Adds this edit to the file's [`LinePlan`].
    ///
    /// Apply calls this for every line edit of one file, then
    /// [`LinePlan::rebuild`] turns that plan into the file's new lines.
    fn rebuild(
        &self,
        file: &Path,
        source_lines: &[String],
        plan: &mut LinePlan,
    ) -> Result<(), String>;

    /// Joins `next` onto this edit when the two are one adjacent run.
    fn extend(&mut self, _next: &dyn Change) -> bool {
        false
    }

    /// The first old line and the first new line, when this edit can be joined
    /// to the one before it.
    fn start(&self) -> Option<LineStart> {
        None
    }

    /// The line text a following edit would append, when this edit can merge.
    fn text(&self) -> Option<&str> {
        None
    }

    /// Appends one following line onto this edit.
    ///
    /// The text of a joined run is stored as one string, with a newline between
    /// lines. A kind that does not join, such as a span change, leaves its
    /// text unchanged and returns false.
    fn append_text(&mut self, _text: &str) -> bool {
        false
    }

    /// Whether this edit is a full-line comment.
    ///
    /// The semdif writes `isComment: true` and leaves the attribute out when
    /// this is false. A span change is not a comment change. Adjacent line
    /// edits join only when this flag matches.
    fn is_comment(&self) -> bool {
        false
    }

    /// Whether this edit is insignificant whitespace.
    ///
    /// The semdif writes `isWhitespace: true` and leaves the attribute out when
    /// this is false. A span change is not a whitespace change. Apply replays
    /// the line text and does not read this flag. A line may also be a comment.
    /// Adjacent line edits join only when this flag matches.
    fn is_whitespace(&self) -> bool {
        false
    }
}

/// A directory removed from the tree.
pub(crate) trait RemovedDirectory {
    fn directory(&self) -> &str;
}

/// A file added to the tree.
pub(crate) trait AddedFile {
    fn path(&self) -> &str;
}

/// The first old line and the first new line of a line edit that can be joined
/// to the one before it.
///
/// The length on each side is known by the change being extended. A removal
/// has a new length of zero, so `new` is the line that follows it. An addition
/// has an old length of zero, so `old` is the line it is inserted before.
#[derive(Clone, Copy)]
pub(crate) struct LineStart {
    pub(super) old: usize,
    pub(super) new: usize,
}

/// Line edits gathered for one file during apply.
///
/// [`crate::apply`] is the only user. When a file's changes include line edits
/// and do not replace the whole file, apply creates one plan, asks each line
/// edit to add itself, and then rebuilds the file's lines from it. A rename,
/// an added or deleted file, a directory change, a hash with no line edits, or
/// a whole-file replacement never builds one. See [`LinePlan::rebuild`].
pub(crate) struct LinePlan {
    modified: BTreeMap<usize, String>,
    removed: BTreeSet<usize>,
    added: Vec<(usize, usize, String)>,
}

impl LinePlan {
    pub(crate) fn new() -> Self {
        Self {
            modified: BTreeMap::new(),
            removed: BTreeSet::new(),
            added: Vec::new(),
        }
    }

    pub(super) fn replace(
        &mut self,
        file: &Path,
        line_no: usize,
        text: String,
    ) -> Result<(), String> {
        if self.modified.insert(line_no, text).is_some() {
            return Err(format!(
                "line {line_no} is modified more than once in {}",
                file.display()
            ));
        }
        Ok(())
    }

    pub(super) fn remove_range(
        &mut self,
        file: &Path,
        old: usize,
        old_end: usize,
    ) -> Result<(), String> {
        if old_end < old {
            return Err(format!(
                "line {old}-{old_end} is not a removal range in {}",
                file.display()
            ));
        }
        for line in old..=old_end {
            if !self.removed.insert(line) {
                return Err(format!(
                    "line {line} is removed more than once in {}",
                    file.display()
                ));
            }
        }
        Ok(())
    }

    pub(super) fn insert(
        &mut self,
        file: &Path,
        old: usize,
        new: usize,
        text: &str,
    ) -> Result<(), String> {
        for (offset, line) in text.split('\n').enumerate() {
            let line_no = new
                .checked_add(offset)
                .ok_or_else(|| format!("cannot insert before line {old} in {}", file.display()))?;
            self.added.push((old, line_no, line.to_string()));
        }
        Ok(())
    }

    /// Builds the new lines of one file from the edits gathered here.
    ///
    /// Apply calls this once, after the file's old hash has matched, for a
    /// text file whose changes are line edits. The lines are hashed and
    /// written only when that new hash matches the semdif file. A mismatch
    /// leaves the file on disk unchanged, and this plan is dropped with it.
    pub(crate) fn rebuild(self, file: &Path, lines: &[String]) -> Result<Strings, String> {
        let Self {
            modified,
            removed,
            mut added,
        } = self;
        added.sort_by_key(|(old, new, _)| (*old, *new));
        let count = lines.len();
        for old in modified.keys().chain(removed.iter()) {
            if *old == 0 || *old > count {
                return Err(format!(
                    "line {old} is outside {} which has {count} lines",
                    file.display()
                ));
            }
        }
        for (old, _, _) in &added {
            if *old == 0 || *old > count + 1 {
                return Err(format!(
                    "cannot insert before line {old} in {}: file has {count} lines",
                    file.display()
                ));
            }
        }
        for old in modified.keys() {
            if removed.contains(old) {
                return Err(format!(
                    "line {old} is both modified and removed in {}",
                    file.display()
                ));
            }
        }

        let mut rebuilt = Vec::new();
        for old in 1..=count {
            for (_, _, text) in added.iter().filter(|(before, _, _)| *before == old) {
                rebuilt.push(text.clone());
            }
            if removed.contains(&old) {
                continue;
            }
            if let Some(text) = modified.get(&old) {
                rebuilt.push(text.clone());
            } else {
                rebuilt.push(lines[old - 1].clone());
            }
        }
        for (_, _, text) in added.iter().filter(|(before, _, _)| *before == count + 1) {
            rebuilt.push(text.clone());
        }
        Ok(rebuilt)
    }
}

pub(super) fn applied_with_its_file(kind: &str) -> Result<(), String> {
    Err(format!("{kind} is applied with its file"))
}

#[cfg(test)]
mod tests {
    use super::{parse_file_scope, Scope, ScopeKind};

    #[test]
    fn a_method_scope_names_the_file_and_the_block() {
        let scope = parse_file_scope("src/main.rs[Count]").unwrap();
        assert_eq!(scope.as_str(), "src/main.rs[Count]");
        assert_eq!(scope.path(), "src/main.rs");
        match scope.kind() {
            ScopeKind::Block { name, .. } => assert_eq!(name, "Count"),
            other => panic!("named block parsed as {other:?}"),
        }
        assert_eq!(
            parse_file_scope("src/main.rs").unwrap(),
            Scope::file("src/main.rs")
        );
        assert_eq!(
            parse_file_scope("src/main.rs[Count").unwrap().as_str(),
            "src/main.rs[Count"
        );
    }

    #[test]
    fn a_scope_widens_to_its_parent_and_a_file_can_tighten() {
        let file = Scope::file("src/main.rs");
        assert_eq!(file.parent(), Scope::directory("src"));
        assert_eq!(
            Scope::file("src/pkg/main.rs").parent(),
            Scope::directory("src/pkg")
        );
        assert_eq!(
            Scope::directory("src/pkg").parent(),
            Scope::directory("src")
        );
        assert_eq!(Scope::file("main.rs").parent(), Scope::global());
        assert_eq!(Scope::directory("src").parent(), Scope::global());
        assert_eq!(Scope::global().parent(), Scope::global());

        let lines = file.at_lines(4, 6).expect("file");
        assert_eq!(lines, Scope::lines("src/main.rs", 4, 6));
        assert_eq!(lines.parent(), file);
        assert_eq!(
            file.at_lines(4, 4).expect("file"),
            Scope::line("src/main.rs", 4)
        );

        let block = file.at_block("Count").expect("file");
        assert_eq!(block, Scope::block("src/main.rs", "Count"));
        assert_eq!(block.parent(), file);

        let global = Scope::global();
        assert_eq!(global.at_block("Count"), Err(&global));
        let directory = Scope::directory("src");
        assert_eq!(directory.at_lines(4, 6), Err(&directory));
        let named = Scope::block("src/main.rs", "Count");
        assert_eq!(named.at_block("Other"), Err(&named));
        let line = Scope::line("src/main.rs", 4);
        assert_eq!(line.at_lines(4, 6), Err(&line));
        assert_eq!(
            Scope::directory("src").tighten_error(),
            "scope src is a directory"
        );
        assert_eq!(Scope::global().tighten_error(), "scope . is a global scope");
    }
}
