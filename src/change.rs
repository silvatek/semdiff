//! The shared shape of every change record, including how apply rebuilds a file
//! from one.
//!
//! A change record implements [`Change`]. That trait is what every record has:
//! its semdif type, how widely it applies, the details it records, and how it
//! is replayed on its own. [`ChangeList`] holds the changes from one
//! comparison. A record that also edits lines, replaces a file, or removes a
//! directory implements that narrower trait and reveals it from [`Change`].
//!
//! Directory changes, file changes, line changes, span changes, and the scope
//! they share live in their own modules. The list that holds the changes does
//! too. Every change names its scope with [`Scope`]. A span is a portion of
//! one line. When the line has more than one change of the same kind, the
//! scope is a span on that one line, written `path:line(start-end)`. A rename
//! or an import move that covers several files names the directory instead.

mod changelist;
mod directory;
mod file;
mod line;
mod scope;
mod span;

pub(crate) use changelist::ChangeList;
pub(crate) use directory::{DirectoryChange, Operation};
pub(crate) use file::{FileAdded, FileChanged, FileDeleted, FileMoved, FileRenamed};
pub(crate) use line::{
    merge_adjacent, promote_named_blocks, whitespace_match_adjustment, LineAdded, LineModified,
    LineRemoved, NamedBlockAdded, NamedBlockRemoved,
};
pub(crate) use scope::Scope;
#[cfg_attr(not(test), allow(unused_imports))]
pub(crate) use scope::ScopeKind;
pub(crate) use span::{
    disambiguate_file, disambiguate_line, merge_identifier_files, merge_identifier_spans,
    merge_import_files, merge_import_spans, ConstantChanged, ExpressionChanged, IdentifierRenamed,
    ImportMoved, SourceText, WhitespaceAdded, WhitespaceRemoved, WordChanged,
};

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::filesystem::FileSystem;
use crate::semdif::SemdifFields;
use crate::Strings;

/// The part of the source a change describes.
///
/// This is not the scope. A rename limited to a directory is still a span.
/// The HTML writer paints a line as a whole cell and a span as the changed
/// characters. A file or a directory is not painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChangeLevel {
    /// A directory added to or removed from the tree.
    Directory,
    /// A file added, removed, renamed, moved, or replaced as a whole.
    File,
    /// A whole line, including a named block.
    Line,
    /// A piece of a line, including a rename across a directory.
    Span,
}

/// What every change has.
///
/// A list of changes holds `Box<dyn Change>`, so a rename, a line edit, and a
/// directory deletion can sit together. A kind reveals the narrower traits it
/// implements. The defaults say that this kind does not.
pub(crate) trait Change {
    /// The semdif type name, such as `line-removed`.
    fn kind(&self) -> &'static str;

    /// Whether this change is a directory, a file, a line, or a span.
    fn level(&self) -> ChangeLevel;

    /// Whether this change adds, removes, or modifies.
    ///
    /// `1` adds, `-1` removes, and `0` modifies. A kind that adds or removes
    /// says which.
    fn direction(&self) -> i8 {
        0
    }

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

    /// The named details of this change.
    ///
    /// The semdif writer adds each one to the record. A detail that does not
    /// apply is left out.
    fn fields(&self) -> SemdifFields;

    /// Replays this change on its own.
    ///
    /// A content edit is replayed with the other edits of its file, so the
    /// default reports that instead of changing anything.
    fn apply(&self, _fs: &dyn FileSystem, _source: &Path) -> Result<(), String> {
        applied_with_its_file(self.kind())
    }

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

    /// The original word and the updated word, when this change is one word.
    ///
    /// The texts are the old name and the new name of a matching rename. The
    /// word joins that rename. A word with any other text stays a word change.
    fn word_change(&self) -> Option<(&str, &str)> {
        None
    }

    /// The old piece and the new piece, when this change replaces one span.
    ///
    /// An identifier rename, an import move, a constant change, and an
    /// expression change record both. A line edit records one side, so it
    /// returns none.
    fn replaced_text(&self) -> Option<(&str, &str)> {
        None
    }

    /// The bytes of the old line this change covers, when it records where it starts.
    ///
    /// The pair is the byte offset and the offset just past the old text.
    /// `None` means this change does not record a place on the line.
    fn covered(&self) -> Option<(usize, usize)> {
        None
    }

    /// Tightens this change's scope to the characters it covers on `line`.
    ///
    /// The scope has to be one old line. `line` is that old line. A change
    /// that does not cover a place on the line keeps the line.
    fn limit_to_characters(&mut self, _line: &str) {}

    /// How many spans widened to this change, including the one kept.
    fn spans(&self) -> usize {
        1
    }

    /// Counts one more span that widened to this change.
    fn increment_spans(&mut self) {}

    /// The category and identifier of a named block, when this change records one.
    fn named_block(&self) -> Option<NamedBlock<'_>> {
        None
    }

    /// Byte ranges of the old piece on this old line of `path`.
    ///
    /// `None` means this change is not a span. An empty list means `line`
    /// does not hold the piece. A line span that must hold the piece, and
    /// does not, is an error. A directory span uses `path` as the file under
    /// that directory.
    fn old_ranges(
        &self,
        _path: &str,
        _line_no: usize,
        _line: &str,
    ) -> Result<Option<Vec<(usize, usize)>>, String> {
        Ok(None)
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

    /// The text this span writes in place of its old ranges.
    ///
    /// A whitespace addition returns the inserted spaces and tabs. A
    /// whitespace removal returns an empty string. A rename, a constant, and
    /// an expression store both pieces in [`Change::replaced_text`] and
    /// return none here.
    fn span_replacement(&self) -> Option<&str> {
        None
    }

    /// More lines for the HTML summary, after the scope.
    ///
    /// A whitespace span names where it starts, and either the inserted text
    /// or how many characters were removed.
    fn summary_note(&self) -> Option<String> {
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

    /// Whether the dialect understood this change.
    ///
    /// A named block, an identifier rename, an import move, a constant, an
    /// expression, and a span that inserts or deletes spaces do. So does a
    /// line the dialect read as a comment or as whitespace only. A line the
    /// dialect did not read that way, and a file or directory change, do not.
    /// The HTML writer uses this with [`Change::direction`] to choose a
    /// line's color. A span's color follows its direction.
    fn is_semantic(&self) -> bool {
        false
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

/// The category and identifier recorded on a named block.
///
/// `category` is the shared kind, such as `function` or `method`. `name` is
/// the identifier that follows the dialect's keyword.
pub(crate) struct NamedBlock<'a> {
    pub(crate) category: &'a str,
    pub(crate) name: &'a str,
}

/// The path and old lines of one import move.
///
/// `file` is the file the move already covers. `start` and `end` are the old
/// lines in that file. A move of one line has the same start and end. The
/// merge reads the two paths the way an identifier rename reads its names.
pub(crate) struct ImportMove<'a> {
    pub(crate) file: &'a str,
    pub(crate) old_path: &'a str,
    pub(crate) new_path: &'a str,
    pub(crate) start: usize,
    pub(crate) end: usize,
}

/// A change applied with the other edits of one file.
///
/// Apply groups these by [`Content::file`], checks the old hash, builds the
/// new bytes, checks the new hash, and writes the file once. For a line
/// change, that file is the change's scope. For a span change, the scope names
/// the old lines and the file is their path. A rename whose scope is a
/// directory joins the batch of each file it covers.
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
    /// this is false. A span change leaves this false. A whitespace span is
    /// its own record. Apply replays the line text and does not read this
    /// flag. A line may also be a comment. Adjacent line edits join only when
    /// this flag matches.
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

/// One substitution of a byte range on a source line.
///
/// The range is measured on the original line. Several substitutions on one
/// line are applied from right to left, so an earlier occurrence stays put.
struct Substitution {
    line: usize,
    start: usize,
    end: usize,
    text: String,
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
    substitutions: Vec<Substitution>,
}

impl LinePlan {
    pub(crate) fn new() -> Self {
        Self {
            modified: BTreeMap::new(),
            removed: BTreeSet::new(),
            added: Vec::new(),
            substitutions: Vec::new(),
        }
    }

    /// Replaces `line[start..end]` with `text` when the file is rebuilt.
    ///
    /// The offsets are bytes on the original line. Another substitution on
    /// that line is kept, and the two are applied together.
    pub(super) fn substitute(
        &mut self,
        file: &Path,
        line_no: usize,
        start: usize,
        end: usize,
        text: String,
    ) -> Result<(), String> {
        if start > end {
            return Err(format!(
                "line {line_no} has overlapping edits in {}",
                file.display()
            ));
        }
        self.substitutions.push(Substitution {
            line: line_no,
            start,
            end,
            text,
        });
        Ok(())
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
            substitutions,
        } = self;
        added.sort_by_key(|(old, new, _)| (*old, *new));
        let count = lines.len();
        for old in modified
            .keys()
            .chain(removed.iter())
            .chain(substitutions.iter().map(|edit| &edit.line))
        {
            if *old == 0 || *old > count {
                return Err(format!(
                    "line {old} is outside {} which has {count} lines",
                    file.display()
                ));
            }
        }
        let substituted = substituted_lines(file, lines, &substitutions, &modified, &removed)?;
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
            if let Some(text) = substituted.get(&old) {
                rebuilt.push(text.clone());
            } else if let Some(text) = modified.get(&old) {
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

    /// Whether rebuilding drops or rewrites old line `line`.
    ///
    /// A line that is removed, replaced, or substituted is not copied through.
    /// The HTML view uses that to tell an unchanged line from an edit.
    pub(crate) fn changes_line(&self, line: usize) -> bool {
        self.removes_line(line)
            || self.modified.contains_key(&line)
            || self.substitutions.iter().any(|edit| edit.line == line)
    }

    /// Whether rebuilding drops old line `line`.
    pub(crate) fn removes_line(&self, line: usize) -> bool {
        self.removed.contains(&line)
    }

    /// How many lines are inserted before old line `before`.
    ///
    /// `before` may be one past the last old line, which is where a trailing
    /// addition is inserted.
    pub(crate) fn inserted_before(&self, before: usize) -> usize {
        self.added
            .iter()
            .filter(|(old, _, _)| *old == before)
            .count()
    }
}

/// The lines that substitutions rewrite, with every edit of a line applied.
///
/// Edits are taken from the original line and applied from the right, so a
/// later occurrence does not shift an earlier one. A line that is also
/// replaced or removed is an error.
fn substituted_lines(
    file: &Path,
    lines: &[String],
    substitutions: &[Substitution],
    modified: &BTreeMap<usize, String>,
    removed: &BTreeSet<usize>,
) -> Result<BTreeMap<usize, String>, String> {
    let mut grouped: BTreeMap<usize, Vec<&Substitution>> = BTreeMap::new();
    for substitution in substitutions {
        grouped
            .entry(substitution.line)
            .or_default()
            .push(substitution);
    }
    let mut replaced = BTreeMap::new();
    for (line, mut edits) in grouped {
        if modified.contains_key(&line) || removed.contains(&line) {
            return Err(format!(
                "line {line} is modified more than once in {}",
                file.display()
            ));
        }
        edits.sort_by(|left, right| right.start.cmp(&left.start).then(right.end.cmp(&left.end)));
        let mut text = lines[line - 1].clone();
        let mut limit = text.len();
        for edit in edits {
            if edit.start > edit.end
                || edit.end > limit
                || !text.is_char_boundary(edit.start)
                || !text.is_char_boundary(edit.end)
            {
                return Err(format!(
                    "line {line} has overlapping edits in {}",
                    file.display()
                ));
            }
            text.replace_range(edit.start..edit.end, &edit.text);
            limit = edit.start;
        }
        replaced.insert(line, text);
    }
    Ok(replaced)
}

pub(super) fn applied_with_its_file(kind: &str) -> Result<(), String> {
    Err(format!("{kind} is applied with its file"))
}
